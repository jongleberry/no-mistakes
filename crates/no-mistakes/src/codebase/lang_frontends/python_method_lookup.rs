// __getattribute__ intercepts even a directly defined method. Propagate the
// hook through known ancestry even if an unrelated base prevents C3 ordering.
fn intercepted_classes(facts: &LangFactMap) -> BTreeSet<PythonClassId> {
    let mut children = BTreeMap::<_, Vec<_>>::new();
    let mut pending = Vec::new();
    for (id, class) in &facts.python_methods.classes {
        if class.methods.contains("__getattribute__")
            || class.unknown_methods.contains("__getattribute__")
        {
            pending.push(id);
        }
        for base in &class.bases {
            if let Some(parent) = resolve_type(facts, &id.file, base) {
                children.entry(parent).or_default().push(id);
            }
        }
    }
    let mut result = BTreeSet::new();
    while let Some(id) = pending.pop() {
        if result.insert(id.clone()) {
            pending.extend(children.remove(id).unwrap_or_default());
        }
    }
    result
}
