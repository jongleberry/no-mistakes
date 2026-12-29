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
                    let constructor_replaced = matches!(owner, PythonTypeRef::Constructed(_))
                        && constructor_replacement_uncertain(facts, &class, &mut c3_cache);
                    let resolution = if constructor_replaced {
                        MethodResolution::Unknown
                    } else {
                        resolve_method(facts, &class, &target.method, &mut c3_cache)
                    };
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
            (facts.python_methods.classes.contains_key(&id)
                && !facts.python_methods.ambiguous_classes.contains(&id)
                && !nested_path_rebound(facts, source, raw))
            .then_some(id)
        }
        PythonTypeRef::Constructed(inner) | PythonTypeRef::Subscripted(inner) => {
            resolve_type(facts, source, inner)
        }
        PythonTypeRef::Module(raw) => resolve_module_type(facts, raw, &mut BTreeSet::new()),
        PythonTypeRef::Object => Some(object_id()),
    }
}

fn constructor_replacement_uncertain(
    facts: &LangFactMap,
    class_id: &PythonClassId,
    cache: &mut C3Cache,
) -> bool {
    let Some(order) = c3_linearization(facts, class_id, &mut Vec::new(), cache) else {
        return true;
    };
    order.into_iter().any(|id| {
        if is_object(&id) {
            return false;
        }
        facts.python_methods.classes.get(&id).is_none_or(|class| {
            class.methods.contains("__new__") || class.unknown_methods.contains("__new__")
        })
    })
}
