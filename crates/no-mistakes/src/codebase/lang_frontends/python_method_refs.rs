use super::facts::LangFactMap;
use super::python_symbol_types::{PythonBinding, PythonClass, PythonSymbols, PythonTypeRef};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PythonClassId {
    file: PathBuf,
    name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PythonMethodUse {
    pub file: PathBuf,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PythonReceiverCall {
    file: PathBuf,
    line: u32,
    owner: Option<PythonTypeRef>,
    self_receiver: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[doc(hidden)]
pub struct PythonMethodIndex {
    classes: BTreeMap<PythonClassId, PythonClass>,
    ambiguous_classes: BTreeSet<PythonClassId>,
    ambiguous_methods: BTreeMap<PythonClassId, BTreeSet<String>>,
    module_bindings: BTreeMap<PathBuf, BTreeMap<String, Vec<PythonBinding>>>,
    calls_by_method: BTreeMap<String, Vec<PythonReceiverCall>>,
}

impl PythonMethodIndex {
    pub(crate) fn add_file(&mut self, file: &Path, symbols: PythonSymbols) {
        self.module_bindings
            .insert(file.to_path_buf(), symbols.module_bindings.clone());
        for class in symbols.classes {
            let id = PythonClassId {
                file: file.to_path_buf(),
                name: class.name.clone(),
            };
            if let Some(existing) = self.classes.get(&id) {
                self.ambiguous_classes.insert(id.clone());
                let methods = self
                    .ambiguous_methods
                    .entry(id.clone())
                    .or_insert_with(|| existing.methods.clone());
                methods.extend(class.methods.clone());
            }
            self.classes.insert(id, class);
        }
        for call in symbols.member_calls {
            self.calls_by_method
                .entry(call.member)
                .or_default()
                .push(PythonReceiverCall {
                    file: file.to_path_buf(),
                    line: call.line,
                    owner: call.owner,
                    self_receiver: call.self_receiver,
                });
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PythonMethodTarget {
    pub method: String,
    owners: BTreeSet<PythonClassId>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PythonMethodMatches {
    pub certain: Vec<PythonMethodUse>,
    pub uncertain: Vec<PythonMethodUse>,
}

/// One query view owns one immutable set of Python facts. Class order is
/// independent of the method, while callers and gaps consume the same target
/// consecutively. Keep only that target so a large export list stays bounded.
#[derive(Default)]
pub(crate) struct PythonMethodResolver {
    orders: C3Cache,
    last: Option<(PythonMethodTarget, std::sync::Arc<PythonMethodMatches>)>,
}

impl PythonMethodResolver {
    pub(crate) fn resolve(
        &mut self,
        facts: &LangFactMap,
        target: &PythonMethodTarget,
    ) -> std::sync::Arc<PythonMethodMatches> {
        if let Some((previous, matches)) = &self.last {
            if previous == target {
                return std::sync::Arc::clone(matches);
            }
        }
        let matches = std::sync::Arc::new(resolve_calls(facts, target, &mut self.orders));
        self.last = Some((target.clone(), std::sync::Arc::clone(&matches)));
        matches
    }
}

pub(crate) fn python_method_target(
    facts: &LangFactMap,
    declaration: &Path,
    symbol: &str,
) -> Option<PythonMethodTarget> {
    if !facts.files.contains_key(declaration) {
        return None;
    }
    let index = &facts.python_methods;
    let (method, owners) = if let Some((owner, method)) = symbol.rsplit_once('.') {
        if owner.is_empty() || method.is_empty() {
            return None;
        }
        let id = PythonClassId {
            file: declaration.to_path_buf(),
            name: owner.to_owned(),
        };
        let class = index.classes.get(&id)?;
        (class.methods.contains(method)
            || index
                .ambiguous_methods
                .get(&id)
                .is_some_and(|methods| methods.contains(method)))
        .then(|| (method.to_owned(), BTreeSet::from([id])))?
    } else {
        let owners: BTreeSet<_> = index
            .classes
            .iter()
            .filter(|(id, class)| {
                id.file == declaration
                    && (class.methods.contains(symbol)
                        || index
                            .ambiguous_methods
                            .get(*id)
                            .is_some_and(|methods| methods.contains(symbol)))
            })
            .map(|(id, _)| id.clone())
            .collect();
        (!owners.is_empty()).then(|| (symbol.to_owned(), owners))?
    };
    Some(PythonMethodTarget { method, owners })
}

include!("python_method_refs_resolution.rs");
include!("python_method_lookup.rs");
include!("python_method_refs_c3.rs");
include!("python_method_refs_modules.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "python_method_refs_tests.rs"]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "python_method_refs_edge_tests.rs"]
mod edge_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "python_method_refs_edge_owner_tests.rs"]
mod edge_owner_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "python_method_refs_member_write_tests.rs"]
mod member_write_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "python_method_refs_dispatch_tests.rs"]
mod dispatch_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "python_method_refs_own_tests.rs"]
mod own_tests;
