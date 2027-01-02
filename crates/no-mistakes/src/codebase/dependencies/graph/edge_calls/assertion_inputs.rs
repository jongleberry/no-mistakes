type AssertionInputs =
    FxHashMap<PathBuf, FxHashMap<(u32, InvocationKind), Vec<(usize, AssertionInput)>>>;

#[derive(PartialEq, Eq, Hash)]
pub(crate) struct ForwardedTableInput {
    pub(crate) site: ResolvedCallSite,
    pub(crate) failed_sources: std::collections::BTreeSet<PathBuf>,
    pub(crate) dispatches: Vec<((PathBuf, u32), Vec<AssertionMember>)>,
}

impl ForwardedTableInput {
    pub(crate) fn has_members(&self) -> bool {
        self.dispatches.iter().any(|(_, members)| !members.is_empty())
    }

    pub(crate) fn members_for(&self, call: &ResolvedCallSite) -> &[AssertionMember] {
        self.dispatches
            .iter()
            .find(|((file, offset), _)| *offset == call.offset && file.as_path() == call.file.as_ref())
            .map_or(&[], |(_, members)| members.as_slice())
    }
}

#[derive(PartialEq, Eq, Hash)]
pub(crate) enum AssertionInput {
    Failed(std::collections::BTreeSet<PathBuf>),
    Parameter(usize),
    Callable(Box<ForwardedAssertionSite>),
    Table(Box<ForwardedTableInput>),
}

impl AssertionInput {
    pub(crate) fn has_table_members(&self) -> bool {
        matches!(self, Self::Table(table) if table.has_members())
    }
}

impl ForwardedAssertionSite {
    pub(crate) fn proves(&self, site: &ResolvedCallSite) -> bool {
        if site.has_unknown_target() || site.targets().is_empty() {
            return false;
        }
        let (target, node) = (&self.site.target, &self.site.target_node);
        site.targets().all(|candidate| match node {
            Some(node) => candidate.node == Some(node),
            None => target.as_known() == Some(candidate.target),
        })
    }
}
