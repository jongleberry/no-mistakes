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
    let direct = (facts.python_methods.classes.contains_key(&id)
        && !facts.python_methods.ambiguous_classes.contains(&id)
        && !nested_path_rebound(facts, file, class_path))
    .then_some(id);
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
            let qualified = rest.map_or(target.clone(), |rest| format!("{target}.{rest}"));
            resolve_module_type(facts, &qualified, seen)
        }
    }
}

fn nested_path_rebound(facts: &LangFactMap, file: &Path, class_path: &str) -> bool {
    let parts: Vec<_> = class_path.split('.').collect();
    for end in 1..parts.len() {
        let parent = parts[..end].join(".");
        let parent_id = PythonClassId {
            file: file.to_path_buf(),
            name: parent.clone(),
        };
        if facts.python_methods.ambiguous_classes.contains(&parent_id) {
            return true;
        }
        let Some(parent_class) = facts.python_methods.classes.get(&parent_id) else {
            if parts[end] == "<locals>" || parent.ends_with(".<locals>") {
                continue;
            }
            return true;
        };
        if parent_class.rebound_members.contains(parts[end]) {
            return true;
        }
    }
    false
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
