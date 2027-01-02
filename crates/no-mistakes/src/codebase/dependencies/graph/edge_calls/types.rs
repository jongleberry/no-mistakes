type FailedCallSources = FxHashMap<u32, std::collections::BTreeSet<std::path::PathBuf>>;
type FailedExportSources = FxHashMap<
    (std::path::PathBuf, String),
    std::sync::Arc<std::collections::BTreeSet<std::path::PathBuf>>,
>;

#[derive(Default)]
struct CallPrerequisites {
    calls: FxHashMap<std::path::PathBuf, FailedCallSources>,
    exports: FailedExportSources,
    escaped_callables: FxHashSet<NodeId>,
}

impl CallPrerequisites {
    fn extend(&mut self, other: Self) {
        self.calls.extend(other.calls);
        self.exports.extend(other.exports);
        self.escaped_callables.extend(other.escaped_callables);
    }
}
type OpaqueExternalMembers = FxHashMap<u32, FxHashSet<String>>;

/// A non-collapsing, statically resolved call occurrence. Graph edges dedupe
/// adjacency; policy consumers use these records when each source line matters.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ResolvedCallSite {
    pub file: Arc<Path>,
    pub caller: Option<Arc<str>>,
    /// Opaque identity paired with `caller` for graph traversal only.
    pub caller_id: Option<crate::codebase::dependencies::extract::CallableId>,
    pub line: u32,
    /// Zero-based source byte where the invocation starts. This distinguishes
    /// multiple forbidden calls on the same source line.
    pub offset: u32,
    pub invocation: crate::codebase::dependencies::extract::InvocationKind,
    /// Exact source spelling, kept apart from canonical target selectors.
    pub source_callee: Arc<str>,
    pub target: ResolvedCallTarget,
    /// Rare alternatives and provenance lists kept out-of-line.
    pub extras: Option<Box<CallSiteExtras>>,
    /// Exact target of this occurrence in the canonical call graph.
    pub target_node: Option<Box<NodeId>>,
}

include!("extras.rs");

pub fn call_is_reachable(
    facts: &TsFileFacts,
    caller_id: Option<crate::codebase::dependencies::extract::CallableId>,
    offset: u32,
) -> bool {
    let ranges = &facts.unreachable_call_ranges;
    let end = ranges.partition_point(|(owner, start, _)| (*owner, *start) <= (caller_id, offset));
    end == 0 || {
        let (owner, _, until) = ranges[end - 1];
        owner != caller_id || offset >= until
    }
}

impl ResolvedCallSite {
    pub fn is_reachable(&self, facts: &TsFileFacts) -> bool {
        call_is_reachable(facts, self.caller_id, self.offset)
    }

    fn source_node(&self, interner: &crate::codebase::analysis_session::PathInterner) -> NodeId {
        self.caller.as_deref().map_or_else(
            || NodeId::file_in(interner, &self.file),
            |caller| NodeId::scoped_in(interner, &self.file, caller, self.caller_id),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ResolvedCallTarget {
    Global {
        name: Arc<str>,
    },
    ModuleExport {
        specifier: Arc<str>,
        export_path: Arc<str>,
        repository_target: Option<Box<(Arc<Path>, Arc<str>)>>,
        callable_id: Option<crate::codebase::dependencies::extract::CallableId>,
    },
    RepositoryFunction {
        file: Arc<Path>,
        scope: Arc<str>,
    },
    /// Known possible callees of this one occurrence, without inventing calls.
    Alternatives(std::sync::Arc<ResolvedCallAlternatives>),
    Unknown,
}

include!("target_alternatives.rs");

fn module_export_target(
    interner: &PathInterner,
    file: &CallableFileIndex,
    callee: &str,
    repository_target: Option<(std::path::PathBuf, String)>,
    callable_id: Option<crate::codebase::dependencies::extract::CallableId>,
) -> Option<ResolvedCallTarget> {
    let (local, member) = callee
        .split_once('.')
        .map_or((callee, None), |(local, member)| (local, Some(member)));
    bound_export_target(
        interner,
        file.imported.get(local)?,
        member,
        repository_target,
        callable_id,
    )
}

fn bound_export_target(
    interner: &PathInterner,
    binding: &ImportedBinding,
    member: Option<&str>,
    repository_target: Option<(std::path::PathBuf, String)>,
    callable_id: Option<CallableId>,
) -> Option<ResolvedCallTarget> {
    let export_path = match binding.kind {
        crate::codebase::dependencies::extract::ImportedBindingKind::Namespace => {
            interner.intern_str(member?)
        }
        crate::codebase::dependencies::extract::ImportedBindingKind::Named => member
            .map(|member| interner.intern_str(format!("{}.{member}", binding.imported)))
            .unwrap_or_else(|| interner.intern_str(&binding.imported)),
        crate::codebase::dependencies::extract::ImportedBindingKind::Default => member
            .map(|member| interner.intern_str(format!("default.{member}")))
            .unwrap_or_else(|| interner.intern_str("default")),
    };
    Some(ResolvedCallTarget::ModuleExport {
        specifier: interner.intern_str(&binding.specifier),
        export_path,
        repository_target: repository_target
            .map(|(file, scope)| Box::new((interner.intern_path(file), interner.intern_str(scope)))),
        callable_id,
    })
}

fn graph_call_target_node(
    interner: &crate::codebase::analysis_session::PathInterner,
    facts: &dyn TsFactLookup,
    indexes: &CallableResolutionIndexes,
    target: &ResolvedCallTarget,
    local_callable_id: Option<crate::codebase::dependencies::extract::CallableId>,
) -> Option<NodeId> {
    match target {
        ResolvedCallTarget::RepositoryFunction { file, scope } => Some(callable_node_for_call(
            interner,
            facts,
            indexes,
            file,
            scope,
            local_callable_id,
        )),
        ResolvedCallTarget::ModuleExport {
            repository_target: Some(target),
            callable_id,
            ..
        } => Some(callable_node_for_call(
            interner,
            facts,
            indexes,
            &target.0,
            &target.1,
            *callable_id,
        )),
        _ => None,
    }
}

fn callable_node_for_call(
    interner: &crate::codebase::analysis_session::PathInterner,
    facts: &dyn TsFactLookup,
    indexes: &CallableResolutionIndexes,
    file: &std::path::Path,
    scope: &str,
    exact_id: Option<crate::codebase::dependencies::extract::CallableId>,
) -> NodeId {
    let id = exact_id.or_else(|| {
        indexes
            .file(facts, file)
            .and_then(|index| index.unique_scope_id(scope))
    });
    id.map_or_else(
        || NodeId::symbol_in(interner, file, scope),
        |id| NodeId::callable_in(interner, file, scope, id),
    )
}
