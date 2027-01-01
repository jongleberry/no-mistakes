//! A component import evaluates its script at the loader's call depth.
//! Imported intermediaries relay imports without becoming call policy roots.
use super::{module_references, DepGraph, EdgeKind, ImportKind, NodeId, TsFactLookup};
use crate::fx::{fx_map, FxHashMap, FxHashSet};
use std::collections::BTreeSet;
use std::path::PathBuf;

pub(super) fn runtime_import(target: &NodeId, kind: EdgeKind) -> bool {
    matches!(
        kind,
        EdgeKind::Import
            | EdgeKind::WorkspaceImport
            | EdgeKind::Require
            | EdgeKind::ConditionalRequire
            | EdgeKind::DynamicImport
            | EdgeKind::ConditionalDynamicImport
    ) || (kind == EdgeKind::AssetImport
        && target
            .as_file()
            .is_some_and(crate::codebase::ts_source::is_component))
}

#[derive(Default)]
pub struct ComponentLoads {
    pub(super) owners: FxHashSet<NodeId>,
    // File edges coalesce multiple import sites. Only scoped loads need a
    // separate caller index. A static import of the same target still runs.
    deferred: FxHashMap<NodeId, FxHashSet<NodeId>>,
    by_caller: FxHashMap<NodeId, Vec<NodeId>>,
}

impl DepGraph {
    pub fn component_loads(
        &self,
        required: &BTreeSet<PathBuf>,
        owners: FxHashSet<NodeId>,
        facts: Option<&dyn TsFactLookup>,
    ) -> ComponentLoads {
        let mut loads = ComponentLoads {
            owners,
            ..Default::default()
        };
        if loads.owners.is_empty() {
            return loads;
        }
        for file in required {
            let Some(facts) = facts.and_then(|lookup| lookup.get_ts_facts(file)) else {
                continue;
            };
            if !module_references(facts).any(|import| import.function_scope.is_some()) {
                continue;
            }
            let module = NodeId::file(file);
            let scopes = self.import_callers(file, facts);
            for (target, kind) in self.dependencies_of_node(&module).into_iter().flatten() {
                let Some(callers) = scopes.get(target) else {
                    continue;
                };
                if !runtime_import(target, *kind) || callers.contains(&module) {
                    continue;
                }
                loads
                    .deferred
                    .entry(module.clone())
                    .or_default()
                    .insert(target.clone());
                for caller in callers {
                    loads
                        .by_caller
                        .entry(caller.clone())
                        .or_default()
                        .push(target.clone());
                }
            }
        }
        loads
    }

    fn import_callers(
        &self,
        file: &std::path::Path,
        facts: &super::TsFileFacts,
    ) -> FxHashMap<NodeId, Vec<NodeId>> {
        let mut scopes: FxHashMap<_, Vec<_>> = fx_map();
        for import in module_references(facts) {
            if matches!(import.kind, ImportKind::Type | ImportKind::RequireResolve) {
                continue;
            }
            let Some(target) =
                self.resolved_runtime_import_file_for_kind(file, &import.specifier, import.kind)
            else {
                continue;
            };
            let caller = match (&import.function_scope, import.function_scope_id) {
                (Some(name), Some(id)) => NodeId::callable(file, name.clone(), id),
                (Some(name), None) => NodeId::symbol(file, name.clone()),
                _ => NodeId::file(file),
            };
            scopes.entry(NodeId::file(target)).or_default().push(caller);
        }
        scopes
    }

    pub(super) fn relay_component_loads<'a>(
        &'a self,
        loads: &'a ComponentLoads,
        node: &NodeId,
        mut enqueue: impl FnMut(&'a NodeId, bool),
    ) {
        for target in loads.by_caller.get(node).into_iter().flatten() {
            enqueue(target, loads.owners.contains(target));
        }
        if let NodeId::File(file) = node {
            let scripts = self
                .component_scripts
                .get(file.as_ref())
                .filter(|_| loads.owners.contains(node));
            let deferred = loads.deferred.get(node);
            for (target, kind) in self.dependencies_of_node(node).into_iter().flatten() {
                if runtime_import(target, *kind)
                    && !deferred.is_some_and(|set| set.contains(target))
                {
                    let active = scripts.is_some_and(|paths| {
                        paths.resolved.iter().any(|path| {
                            target.as_file() == Some(path) && self.parse_error(path).is_none()
                        })
                    });
                    enqueue(target, active || loads.owners.contains(target));
                }
            }
        }
    }
}
