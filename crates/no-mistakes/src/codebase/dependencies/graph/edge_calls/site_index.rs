include!("site_order.rs");

fn index_sorted_call_sites_by_file(
    sites: &[ResolvedCallSite],
) -> FxHashMap<std::path::PathBuf, std::ops::Range<usize>> {
    let mut index = fx_map();
    let mut start = 0;
    while start < sites.len() {
        let file = &sites[start].file;
        let mut end = start + 1;
        while end < sites.len() && sites[end].file == *file {
            end += 1;
        }
        index.insert(file.clone(), start..end);
        start = end;
    }
    index
}

impl CallableFileIndex {
    fn unique_scope_id(
        &self,
        scope: &str,
    ) -> Option<crate::codebase::dependencies::extract::CallableId> {
        let ids = self.scope_ids_by_display.get(scope)?;
        (ids.len() == 1).then_some(ids[0])
    }
}

impl DepGraph {
    pub(crate) fn opaque_external_member_call(&self, site: &ResolvedCallSite) -> bool {
        self.opaque_external_members
            .get(&site.file)
            .and_then(|offsets| offsets.get(&site.offset))
            .is_some_and(|callees| callees.contains(site.source_callee.as_str()))
            && site.targets().any(|candidate| matches!(candidate.target,
                KnownCallTargetRef::ModuleExport { repository_target: None, .. }))
    }

    /// Call sites in `file`, or an empty slice when the file has none.
    pub fn call_sites_in_file(&self, file: &std::path::Path) -> &[ResolvedCallSite] {
        self.call_sites_by_file
            .get(file)
            .map(|range| &self.resolved_call_sites[range.clone()])
            .unwrap_or(&[])
    }
}

impl DepGraph {
    /// Canonical repository callables exposed by a configured import selector.
    pub(crate) fn module_export_nodes(&self, module: &str, export: &str) -> Vec<NodeId> {
        self.module_files.get(module).into_iter().flatten().filter_map(|file| {
            match self.callable_export_resolutions.get(&(file.clone(), export.to_string()))? {
                ExportedCallableResolution::Callable(file, scope, Some(id)) => Some(NodeId::callable(file, scope.clone(), *id)),
                ExportedCallableResolution::Callable(file, scope, None) => Some(NodeId::symbol(file, scope.clone())),
                _ => None,
            }
        }).collect()
    }
}

impl DepGraph {
    pub(crate) fn failed_call_sources_at(
        &self,
        file: &std::path::Path,
        offset: u32,
    ) -> impl Iterator<Item = &std::path::PathBuf> {
        self.call_prerequisites.calls.get(file).and_then(|sites| sites.get(&offset)).into_iter().flatten()
    }

    pub(crate) fn failed_call_sources(&self, site: &ResolvedCallSite) -> impl Iterator<Item = &std::path::PathBuf> {
        self.failed_call_sources_at(&site.file, site.offset)
    }

    pub(crate) fn failed_call_sites(&self) -> impl Iterator<Item = &ResolvedCallSite> {
        self.call_prerequisites.calls.iter().flat_map(|(file, failures)| {
            self.call_sites_in_file(file).iter().filter(move |site| {
                failures
                    .get(&site.offset)
                    .is_some_and(|sources| !sources.is_empty())
            })
        })
    }

    pub(crate) fn failed_export_sources(
        &self,
        file: &std::path::Path,
        export: &str,
    ) -> impl Iterator<Item = &std::path::PathBuf> {
        let key = (crate::codebase::ts_resolver::normalize_path(file), export.to_owned());
        self.call_prerequisites.exports.get(&key).into_iter().flat_map(|sources| sources.iter())
    }
}

include!("module_matches.rs");

impl DepGraph {
    #[doc(hidden)] pub fn file_export_binding(
        &self,
        file: &std::path::Path,
        export: &str,
    ) -> Option<(&std::path::Path, &str)> {
        match self
            .callable_export_resolutions
            .get(&(file.to_path_buf(), export.to_string()))?
        {
            ExportedCallableResolution::Callable(file, local, _)
            | ExportedCallableResolution::Value(file, local) => {
                Some((file.as_path(), local.as_str()))
            }
            _ => None,
        }
    }
}

impl DepGraph {
    #[doc(hidden)] pub fn file_export_receiver_safe(
        &self,
        file: &std::path::Path,
        export: &str,
        facts: &dyn TsFactLookup,
    ) -> bool {
        let Some(ExportedCallableResolution::Callable(producer, local, _)) = self
            .callable_export_resolutions
            .get(&(file.to_path_buf(), export.to_string()))
        else {
            return false;
        };
        facts
            .get_ts_facts(producer)
            .and_then(|facts| facts.module_bindings.as_deref())
            .is_some_and(|module| {
                module.exports.iter().any(|export| {
                    export.specifier.is_none()
                        && export.local == *local
                        && module.receiver_safe_exports.contains(&export.exported)
                })
            })
    }
}

impl DepGraph {
    /// A resolved native export cannot expose one of the importing project's callables.
    #[doc(hidden)] pub fn file_export_is_node_builtin(&self, file: &std::path::Path, name: &str) -> bool {
        matches!(
            self.callable_export_resolutions.get(&(file.to_path_buf(), name.to_owned())),
            Some(ExportedCallableResolution::ExternalModuleExport(specifier, _))
                if specifier.starts_with("node:")
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum DefaultRun {
    Skipped,
    Possible,
    Proven,
}

impl From<bool> for DefaultRun {
    fn from(runs: bool) -> Self {
        if runs { Self::Proven } else { Self::Skipped }
    }
}

type DefaultSlots = FxHashMap<(CallableId, usize), DefaultRun>;
type DefaultExecution = FxHashMap<String, FxHashMap<PathBuf, DefaultSlots>>;
type CallExecution = FxHashMap<PathBuf, FileCallExecution>;

#[derive(Default)]
struct FileCallExecution {
    modules: FxHashMap<String, PathBuf>,
    defaults: FxHashMap<(u32, InvocationKind), DefaultExecution>,
    skipped_bindings: FxHashSet<(u32, InvocationKind, String)>,
    replaced_callers: FxHashSet<CallableId>,
}

impl DepGraph {
    pub(crate) fn skips_all_binding_calls(&self, site: &ResolvedCallSite) -> bool {
        self.call_execution.get(&site.file).is_some_and(|entries| {
            !entries.skipped_bindings.is_empty() && entries.skipped_bindings.contains(
                &(site.offset, site.invocation, site.source_callee.clone()))
        })
    }

    pub(crate) fn default_execution(&self, site: &ResolvedCallSite, target: (&Path, CallableId), index: usize) -> DefaultRun {
        self.call_execution.get(&site.file).and_then(|entries| {
            entries.defaults.get(&(site.offset, site.invocation))
                .and_then(|calls| calls.get(site.source_callee.as_str()))
                .and_then(|files| files.get(target.0))
                .and_then(|slots| slots.get(&(target.1, index)))
        }).copied().unwrap_or(DefaultRun::Skipped)
    }
}

impl DepGraph {
    pub(crate) fn replaced_callers(&self, path: &Path) -> Option<&FxHashSet<CallableId>> {
        self.call_execution.get(path).map(|entry| &entry.replaced_callers)
    }
}
