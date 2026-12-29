fn resolve_module_type(
    facts: &LangFactMap,
    qualified: &str,
    seen: &mut BTreeSet<String>,
) -> Option<PythonClassId> {
    if !seen.insert(qualified.to_owned()) {
        return None;
    }
    let parts: Vec<_> = qualified.split('.').collect();
    for split in (1..parts.len()).rev() {
        let module = parts[..split].join(".");
        let class_path = parts[split..].join(".");
        let Some(paths) = facts.files_by_module.get(&module) else {
            continue;
        };
        if paths.len() != 1 {
            return None;
        }
        return resolve_module_class(facts, paths.iter().next()?, &class_path, seen);
    }
    None
}

fn resolve_module_class(
    facts: &LangFactMap,
    file: &Path,
    class_path: &str,
    seen: &mut BTreeSet<String>,
) -> Option<PythonClassId> {
    let id = PythonClassId {
        file: file.to_path_buf(),
        name: class_path.to_owned(),
    };
    let direct = facts.python_methods.classes.contains_key(&id).then_some(id);
    let (first, rest) = class_path
        .split_once('.')
        .map_or((class_path, None), |(first, rest)| (first, Some(rest)));
    match module_import_target(facts, file, first) {
        ModuleImportTarget::Ambiguous => None,
        ModuleImportTarget::Unbound | ModuleImportTarget::Local => direct,
        ModuleImportTarget::Import(target) => {
            if direct.is_some() {
                return None;
            }
            resolve_module_type(facts, &target, seen).and_then(|base| {
                let Some(rest) = rest else {
                    return Some(base);
                };
                let nested = PythonClassId {
                    file: base.file.clone(),
                    name: format!("{}.{}", base.name, rest),
                };
                facts.python_methods.classes.contains_key(&nested).then_some(nested)
            })
        }
    }
}

enum ModuleImportTarget {
    Unbound,
    Ambiguous,
    Local,
    Import(String),
}

fn module_import_target(facts: &LangFactMap, file: &Path, name: &str) -> ModuleImportTarget {
    let Some(bindings) = facts
        .python_methods
        .module_bindings
        .get(file)
        .and_then(|bindings| bindings.get(name))
    else {
        return ModuleImportTarget::Unbound;
    };
    let mut imports = BTreeSet::new();
    let mut local = false;
    for binding in bindings {
        match binding {
            PythonBinding::Import(target) => {
                imports.insert(target.clone());
            }
            PythonBinding::Class(_) => local = true,
            PythonBinding::Invalid => return ModuleImportTarget::Ambiguous,
        }
    }
    if imports.len() == 1 && !local {
        return ModuleImportTarget::Import(imports.into_iter().next().expect("one import"));
    }
    if imports.is_empty() && local {
        return ModuleImportTarget::Local;
    }
    ModuleImportTarget::Ambiguous
}


