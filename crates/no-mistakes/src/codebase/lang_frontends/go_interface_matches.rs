use super::super::facts::LangFactMap;
use std::collections::BTreeMap;
use std::path::Path;

// A file depends on the contract if T or *T satisfies it. The method set of
// *T includes both receiver forms, so one index answers this existential query.
pub(crate) fn matches(facts: &LangFactMap, mut emit: impl FnMut(&Path, &Path)) {
    let mut declarations = BTreeMap::new();
    let mut methods = BTreeMap::<_, BTreeMap<_, _>>::new();
    let mut contracts = BTreeMap::<_, Vec<_>>::new();
    for file in facts.files.values() {
        let Some(types) = &file.go_types else {
            continue;
        };
        if file
            .path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with("_test.go"))
        {
            continue;
        }
        let package = (file.path.parent(), &types.package);
        for name in &types.concrete {
            declarations.insert((package, name), &file.path);
        }
        for (name, sig) in &types.methods {
            methods
                .entry((package, name))
                .or_default()
                .insert(sig, &file.path);
        }
        for (_, set) in &types.interfaces {
            contracts
                .entry(&set[0])
                .or_default()
                .push((set, &file.path));
        }
    }
    for (key, set) in methods {
        let Some(owner) = declarations.get(&key) else {
            continue;
        };
        for sig in set.keys() {
            let Some(candidates) = contracts.get(sig) else {
                continue;
            };
            for (required, target) in candidates {
                if required.iter().all(|m| set.contains_key(m)) {
                    emit(owner, target);
                    for m in *required {
                        emit(set[m], target);
                    }
                }
            }
        }
    }
}
