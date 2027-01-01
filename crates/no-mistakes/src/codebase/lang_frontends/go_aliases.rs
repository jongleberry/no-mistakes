use super::super::facts::LangFactMap;
use super::{primitive, Method};
use std::collections::BTreeMap;

type Bindings = BTreeMap<String, Option<String>>;

fn canonical<'a>(mut name: &'a str, bindings: &'a Bindings) -> Option<&'a str> {
    // Each hop consumes a distinct declaration unless the aliases form a cycle.
    for _ in 0..=bindings.len() {
        match bindings.get(name) {
            Some(target) => name = target.as_deref()?,
            None => {
                return match name {
                    "byte" => Some("uint8"),
                    "rune" => Some("int32"),
                    _ => primitive(name).then_some(name),
                }
            }
        }
    }
    None
}

fn resolve(method: &mut Method, bindings: &Bindings) -> bool {
    for ty in method.parameters.iter_mut().chain(&mut method.results) {
        let Some(name) = canonical(ty, bindings) else {
            return false;
        };
        if name != ty {
            *ty = name.to_owned();
        }
    }
    true
}

pub(crate) fn normalize(facts: &mut LangFactMap) {
    // Group only the build-selected production files before indexing signatures.
    let mut packages = BTreeMap::new();
    for (path, file) in &mut facts.files {
        let Some(types) = file.go_types.as_deref_mut() else {
            continue;
        };
        if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with("_test.go"))
        {
            continue;
        }
        packages
            .entry((path.parent(), types.package.clone()))
            .or_insert_with(Vec::new)
            .push(types);
    }
    for mut files in packages.into_values() {
        let mut bindings = Bindings::new();
        for file in &mut files {
            for (name, target) in file.bindings.drain(..) {
                bindings
                    .entry(name)
                    .and_modify(|value| *value = None)
                    .or_insert(target);
            }
        }
        for file in files {
            file.methods.retain_mut(|(_, method)| {
                let valid = resolve(method, &bindings);
                if !valid {
                    file.opaque_methods.push(method.name.clone());
                }
                valid
            });
            file.interfaces.retain_mut(|(detail, methods)| {
                let valid = methods.iter_mut().all(|method| resolve(method, &bindings));
                if !valid {
                    file.unsupported_interfaces.push(detail.clone());
                    file.opaque_requirements
                        .extend(methods.iter().map(|m| m.name.clone()));
                }
                valid
            });
        }
    }
}
