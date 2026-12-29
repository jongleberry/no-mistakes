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
    let aliased = expand_alias(facts, source, raw);
    let raw = aliased.as_deref().unwrap_or(raw);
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

