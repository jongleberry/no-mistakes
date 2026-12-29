#[derive(Debug, PartialEq, Eq)]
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
                Some(class) => {
                    let resolution = resolve_method(facts, &class, &target.method);
                    if matches!(resolution, MethodResolution::Absent) && call.self_receiver {
                        MethodResolution::Unknown
                    } else {
                        resolution
                    }
                }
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
    let aliased = expand_alias(facts, source, raw);
    let raw = aliased.as_deref().unwrap_or(raw);
    let direct = PythonClassId {
        file: source.to_path_buf(),
        name: raw.to_owned(),
    };
    if facts.python_methods.classes.contains_key(&direct) {
        return Some(direct);
    }
    if raw.contains('.') {
        if let Some(id) = resolve_qualified_reference(facts, source, raw) {
            return Some(id);
        }
        return resolve_module_type(facts, raw, &mut BTreeSet::new());
    }
    let references = facts.resolved_references.get(source)?;
    let paths = references
        .get(raw)
        .into_iter()
        .flatten()
        .collect::<BTreeSet<_>>();
    if paths.len() != 1 {
        return None;
    }
    let id = PythonClassId {
        file: (*paths.iter().next()?).clone(),
        name: raw.to_owned(),
    };
    facts.python_methods.classes.contains_key(&id).then_some(id)
}

fn resolve_qualified_reference(
    facts: &LangFactMap,
    source: &Path,
    raw: &str,
) -> Option<PythonClassId> {
    let (root, _) = raw.split_once('.')?;
    let paths = facts
        .resolved_references
        .get(source)?
        .get(root)
        .into_iter()
        .flatten()
        .collect::<BTreeSet<_>>();
    if paths.len() != 1 {
        return None;
    }
    let id = PythonClassId {
        file: (*paths.iter().next()?).clone(),
        name: raw.to_owned(),
    };
    facts.python_methods.classes.contains_key(&id).then_some(id)
}

fn expand_alias(facts: &LangFactMap, source: &Path, raw: &str) -> Option<String> {
    facts.files.get(source)?.imports.iter().find_map(|import| {
        let (alias, qualified) = import.split_once('=')?;
        if raw == alias {
            return Some(qualified.to_owned());
        }
        raw.strip_prefix(alias)
            .filter(|rest| rest.starts_with('.'))
            .map(|rest| format!("{qualified}{rest}"))
    })
}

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
    if facts.python_methods.classes.contains_key(&id) {
        return Some(id);
    }
    let (first, rest) = class_path
        .split_once('.')
        .map_or((class_path, None), |(first, rest)| (first, Some(rest)));
    for import in &facts.files.get(file)?.imports {
        let (local, target) = import_binding(import);
        if local != first || !target.contains('.') {
            continue;
        }
        let Some(base) = resolve_module_type(facts, target, seen) else {
            continue;
        };
        let Some(rest) = rest else {
            return Some(base);
        };
        let nested = PythonClassId {
            file: base.file.clone(),
            name: format!("{}.{}", base.name, rest),
        };
        if facts.python_methods.classes.contains_key(&nested) {
            return Some(nested);
        }
    }
    None
}

fn import_binding(import: &str) -> (&str, &str) {
    if let Some((local, target)) = import.split_once('=') {
        (local, target)
    } else {
        (import.rsplit('.').next().unwrap_or(import), import)
    }
}
