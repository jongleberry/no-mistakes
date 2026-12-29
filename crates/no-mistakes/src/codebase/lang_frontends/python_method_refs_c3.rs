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
    for id in order.into_iter().skip(1) {
        if is_object(&id) {
            continue;
        }
        let Some(class) = facts.python_methods.classes.get(&id) else {
            return MethodResolution::Unknown;
        };
        if class.unknown_methods.contains(method) {
            return MethodResolution::Unknown;
        }
        if class.methods.contains(method) {
            return MethodResolution::Owner(id);
        }
    }
    MethodResolution::Absent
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
        let base_id = resolve_type(facts, &class_id.file, base)?;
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
