use no_mistakes_ts_facts::extract::{CallableId, InvocationKind};
use std::path::Path;

/// Top-level classification of a resolved call site's target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallTargetKind<'a> {
    Global {
        name: &'a str,
    },
    ModuleExport {
        specifier: &'a str,
        export_path: &'a str,
    },
    RepositoryFunction {
        file: &'a Path,
        scope: &'a str,
    },
    Alternatives,
    Unknown,
}

/// Borrowed leaf callable identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KnownTargetRef<'a> {
    Global {
        name: &'a str,
    },
    ModuleExport {
        specifier: &'a str,
        export_path: &'a str,
        repository_target: Option<(&'a Path, &'a str)>,
        callable_id: Option<CallableId>,
    },
    RepositoryFunction {
        file: &'a Path,
        scope: &'a str,
    },
}

/// Borrowed symbol node identity for same-file callable target matching.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SymbolNodeRef<'a> {
    pub file: &'a Path,
    pub scope: &'a str,
    pub callable_id: Option<CallableId>,
}

/// Borrowed callable candidate paired with its optional canonical symbol node.
#[derive(Clone, Copy, Debug)]
pub struct CallCandidateRef<'a> {
    pub target: KnownTargetRef<'a>,
    pub symbol_node: Option<SymbolNodeRef<'a>>,
}

/// Read-only view over a resolved call site supplied by the host crate's graph.
pub trait CallSiteView: Sync {
    type TargetsIter<'a>: ExactSizeIterator<Item = CallCandidateRef<'a>>
    where
        Self: 'a;

    fn file(&self) -> &Path;
    fn caller_id(&self) -> Option<CallableId>;
    fn line(&self) -> u32;
    fn offset(&self) -> u32;
    fn invocation(&self) -> InvocationKind;
    fn source_callee(&self) -> &str;
    fn target_kind(&self) -> CallTargetKind<'_>;
    fn alternatives(&self) -> &[Self]
    where
        Self: Sized;
    fn has_unknown_target(&self) -> bool;
    fn targets(&self) -> Self::TargetsIter<'_>;
    fn returned_from(&self) -> &[(String, String)];
    fn typed_from(&self) -> &[(String, String)];
    fn returned_member_from(&self) -> &[(String, String, String)];
}

#[cfg(test)]
pub(crate) mod tests;
