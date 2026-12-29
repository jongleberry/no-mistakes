use super::facts::LangFactMap;
use super::python_symbol_types::{PythonClass, PythonSymbols};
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
    owner: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PythonMethodIndex {
    classes: BTreeMap<PythonClassId, PythonClass>,
    calls_by_method: BTreeMap<String, Vec<PythonReceiverCall>>,
}

impl PythonMethodIndex {
    pub(crate) fn add_file(&mut self, file: &Path, symbols: PythonSymbols) {
        for class in symbols.classes {
            let id = PythonClassId {
                file: file.to_path_buf(),
                name: class.name.clone(),
            };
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
        if owner.is_empty() || method.is_empty() || owner.contains('.') {
            return None;
        }
        let id = PythonClassId {
            file: declaration.to_path_buf(),
            name: owner.to_owned(),
        };
        let class = index.classes.get(&id)?;
        class
            .methods
            .contains(method)
            .then(|| (method.to_owned(), BTreeSet::from([id])))?
    } else {
        let owners: BTreeSet<_> = index
            .classes
            .iter()
            .filter(|(id, class)| id.file == declaration && class.methods.contains(symbol))
            .map(|(id, _)| id.clone())
            .collect();
        (!owners.is_empty()).then(|| (symbol.to_owned(), owners))?
    };
    Some(PythonMethodTarget { method, owners })
}

enum MethodResolution {
    Owner(PythonClassId),
    Absent,
    Unknown,
}

pub(crate) fn python_method_matches(
    facts: &LangFactMap,
    target: &PythonMethodTarget,
) -> PythonMethodMatches {
    let mut matches = PythonMethodMatches::default();
    let Some(calls) = facts.python_methods.calls_by_method.get(&target.method) else {
        return matches;
    };
    for call in calls {
        let resolution = match call.owner.as_deref() {
            Some(owner) => match resolve_type(facts, &call.file, owner) {
                Some(class) => resolve_method(facts, &class, &target.method, &mut BTreeSet::new()),
                None => MethodResolution::Unknown,
            },
            None => MethodResolution::Unknown,
        };
        let use_ = PythonMethodUse {
            file: call.file.clone(),
            line: call.line,
        };
        match resolution {
            MethodResolution::Owner(owner) if target.owners.contains(&owner) => {
                matches.certain.push(use_);
            }
            MethodResolution::Owner(_) | MethodResolution::Absent => {}
            MethodResolution::Unknown => matches.uncertain.push(use_),
        }
    }
    matches.certain.sort();
    matches.certain.dedup();
    matches.uncertain.sort();
    matches.uncertain.dedup();
    matches
}

fn resolve_type(facts: &LangFactMap, source: &Path, raw: &str) -> Option<PythonClassId> {
    let name = raw.rsplit('.').next()?;
    let direct = PythonClassId {
        file: source.to_path_buf(),
        name: name.to_owned(),
    };
    if facts.python_methods.classes.contains_key(&direct) {
        return Some(direct);
    }
    let references = facts.resolved_references.get(source)?;
    let paths = [raw, name]
        .into_iter()
        .filter_map(|key| references.get(key))
        .flatten()
        .collect::<BTreeSet<_>>();
    if paths.len() != 1 {
        return None;
    }
    let id = PythonClassId {
        file: (*paths.iter().next()?).clone(),
        name: name.to_owned(),
    };
    facts.python_methods.classes.contains_key(&id).then_some(id)
}

fn resolve_method(
    facts: &LangFactMap,
    class_id: &PythonClassId,
    method: &str,
    seen: &mut BTreeSet<PythonClassId>,
) -> MethodResolution {
    if !seen.insert(class_id.clone()) {
        return MethodResolution::Unknown;
    }
    let Some(class) = facts.python_methods.classes.get(class_id) else {
        return MethodResolution::Unknown;
    };
    if class.methods.contains(method) {
        return MethodResolution::Owner(class_id.clone());
    }
    for base in &class.bases {
        let Some(base_id) = resolve_type(facts, &class_id.file, base) else {
            return MethodResolution::Unknown;
        };
        match resolve_method(facts, &base_id, method, seen) {
            MethodResolution::Owner(owner) => return MethodResolution::Owner(owner),
            MethodResolution::Unknown => return MethodResolution::Unknown,
            MethodResolution::Absent => {}
        }
    }
    MethodResolution::Absent
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "python_method_refs_tests.rs"]
mod tests;
