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
    let mut c3_cache = BTreeMap::new();
    for call in calls {
        let resolution = match call.owner.as_ref() {
            Some(owner) => match resolve_type(facts, &call.file, owner) {
                Some(class) => {
                    let resolution = resolve_method(facts, &class, &target.method, &mut c3_cache);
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

fn resolve_type(
    facts: &LangFactMap,
    source: &Path,
    type_ref: &PythonTypeRef,
) -> Option<PythonClassId> {
    match type_ref {
        PythonTypeRef::Local(raw) => {
            let id = PythonClassId {
                file: source.to_path_buf(),
                name: raw.clone(),
            };
            facts.python_methods.classes.contains_key(&id).then_some(id)
        }
        PythonTypeRef::Module(raw) => resolve_module_type(facts, raw, &mut BTreeSet::new()),
        PythonTypeRef::Object => Some(object_id()),
    }
}
