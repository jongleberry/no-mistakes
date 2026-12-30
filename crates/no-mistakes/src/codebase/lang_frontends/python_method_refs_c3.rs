type C3Cache = BTreeMap<PythonClassId, Vec<PythonClassId>>;

fn resolve_method(
    facts: &LangFactMap,
    class_id: &PythonClassId,
    method: &str,
    cache: &mut C3Cache,
) -> MethodResolution {
    let Some(class) = facts.python_methods.classes.get(class_id) else {
        return MethodResolution::Unknown;
    };
    if class.unknown_methods.contains(method) {
        return MethodResolution::Unknown;
    }
    if class.methods.contains(method) {
        return MethodResolution::Owner(class_id.clone());
    }
    let Some(order) = c3_linearization(facts, class_id, &mut Vec::new(), cache) else {
        return MethodResolution::Unknown;
    };
    let mut dynamic = dynamic_lookup(class);
    for id in order.into_iter().skip(1) {
        if is_object(&id) {
            continue;
        }
        let Some(class) = facts.python_methods.classes.get(&id) else {
            return MethodResolution::Unknown;
        };
        dynamic |= dynamic_lookup(class);
        if class.unknown_methods.contains(method) {
            return MethodResolution::Unknown;
        }
        if class.methods.contains(method) {
            return MethodResolution::Owner(id);
        }
    }
    if dynamic {
        MethodResolution::Unknown
    } else {
        MethodResolution::Absent
    }
}

fn dynamic_lookup(class: &PythonClass) -> bool {
    ["__getattr__", "__getattribute__"]
        .iter()
        .any(|name| class.methods.contains(*name) || class.unknown_methods.contains(*name))
}

fn c3_linearization(
    facts: &LangFactMap,
    class_id: &PythonClassId,
    active: &mut Vec<PythonClassId>,
    cache: &mut C3Cache,
) -> Option<Vec<PythonClassId>> {
    if is_object(class_id) {
        return Some(vec![class_id.clone()]);
    }
    if let Some(order) = cache.get(class_id) {
        return Some(order.clone());
    }
    if active.contains(class_id) {
        return None;
    }
    if facts.python_methods.ambiguous_classes.contains(class_id) {
        return None;
    }
    let class = facts.python_methods.classes.get(class_id)?;
    if class.unknown_bases {
        return None;
    }
    if class.bases.is_empty() {
        let order = vec![class_id.clone(), object_id()];
        cache.insert(class_id.clone(), order.clone());
        return Some(order);
    }
    active.push(class_id.clone());
    let mut base_ids = Vec::new();
    let mut sequences = Vec::new();
    for base in &class.bases {
        if is_typing_generic(base) {
            continue;
        }
        let base_id = resolve_base_type(facts, &class_id.file, base, active, cache)?;
        let linearization = c3_linearization(facts, &base_id, active, cache)?;
        base_ids.push(base_id);
        sequences.push(linearization);
    }
    active.pop();
    sequences.push(base_ids);
    let mut result = vec![class_id.clone()];
    result.extend(merge_c3(sequences)?);
    cache.insert(class_id.clone(), result.clone());
    Some(result)
}

fn resolve_base_type(
    facts: &LangFactMap,
    file: &Path,
    base: &PythonTypeRef,
    active: &mut Vec<PythonClassId>,
    cache: &mut C3Cache,
) -> Option<PythonClassId> {
    let PythonTypeRef::Subscripted(inner) = base else {
        return resolve_type(facts, file, base);
    };
    let base_id = resolve_type(facts, file, inner)?;
    subscript_identity_proven(facts, &base_id, active, cache).then_some(base_id)
}

fn subscript_identity_proven(
    facts: &LangFactMap,
    class_id: &PythonClassId,
    active: &mut Vec<PythonClassId>,
    cache: &mut C3Cache,
) -> bool {
    let Some(order) = c3_linearization(facts, class_id, active, cache) else {
        return false;
    };
    let mut generic = false;
    let mut identity = false;
    for id in order {
        if is_object(&id) {
            continue;
        }
        let Some(class) = facts.python_methods.classes.get(&id) else {
            return false;
        };
        if class.unknown_methods.contains("__class_getitem__") {
            return false;
        }
        generic |= class.generic;
        if class.methods.contains("__class_getitem__") {
            if !class.identity_subscript {
                return false;
            }
            identity = true;
        }
    }
    generic || identity
}

fn is_typing_generic(base: &PythonTypeRef) -> bool {
    match base {
        PythonTypeRef::Module(module) => module == "typing.Generic",
        PythonTypeRef::Subscripted(inner) => is_typing_generic(inner),
        _ => false,
    }
}

fn merge_c3(sequences: Vec<Vec<PythonClassId>>) -> Option<Vec<PythonClassId>> {
    let mut sequences = sequences;
    let mut result = Vec::new();
    loop {
        sequences.retain(|sequence| !sequence.is_empty());
        if sequences.is_empty() {
            return Some(result);
        }
        let mut selected = None;
        for sequence in &sequences {
            let Some(head) = sequence.first() else {
                continue;
            };
            let blocked = sequences
                .iter()
                .any(|other| other.iter().skip(1).any(|item| item == head));
            if !blocked {
                selected = Some(head.clone());
                break;
            }
        }
        let selected = selected?;
        for sequence in &mut sequences {
            if sequence.first() == Some(&selected) {
                sequence.remove(0);
            }
        }
        result.push(selected);
    }
}

fn object_id() -> PythonClassId {
    PythonClassId {
        file: PathBuf::new(),
        name: "object".to_owned(),
    }
}

fn is_object(id: &PythonClassId) -> bool {
    id.file.as_os_str().is_empty() && id.name == "object"
}
