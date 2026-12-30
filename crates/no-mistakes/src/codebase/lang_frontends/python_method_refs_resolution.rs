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
    let mut polymorphic = None;
    let intercepted = intercepted_classes(facts);
    for call in calls {
        let resolution = match call.owner.as_ref() {
            Some(owner) => match resolve_type(facts, &call.file, owner) {
                Some(class) => {
                    let uncertain = intercepted.contains(&class)
                        || if matches!(owner, PythonTypeRef::Constructed(_)) {
                            constructor_replacement_uncertain(facts, &class, &mut c3_cache)
                        } else {
                            polymorphic
                                .get_or_insert_with(|| {
                                    overridden_receivers(
                                        facts,
                                        &target.method,
                                        &mut c3_cache,
                                        &intercepted,
                                    )
                                })
                                .contains(&class)
                        };
                    if uncertain {
                        MethodResolution::Unknown
                    } else {
                        match resolve_method(facts, &class, &target.method, &mut c3_cache) {
                            MethodResolution::Absent if call.self_receiver => {
                                MethodResolution::Unknown
                            }
                            resolution => resolution,
                        }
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
            class.explicit_metaclass
                || class.methods.contains("__new__")
                || class.unknown_methods.contains("__new__")
        })
    })
}

// A subclass can change dispatch even without defining the method itself
// when its C3 order puts a different base first.
fn overridden_receivers(
    facts: &LangFactMap,
    method: &str,
    cache: &mut C3Cache,
    intercepted: &BTreeSet<PythonClassId>,
) -> BTreeSet<PythonClassId> {
    let mut changed = BTreeSet::new();
    let mut incomplete = Vec::new();
    for (id, class) in &facts.python_methods.classes {
        if class.bases.is_empty() {
            continue;
        }
        let Some(order) = c3_linearization(facts, id, &mut Vec::new(), cache) else {
            let can_override = class.unknown_bases
                || intercepted.contains(id)
                || class.methods.contains(method)
                || class.unknown_methods.contains(method)
                || dynamic_lookup(class);
            if can_override {
                incomplete.push((&id.file, class.bases.as_slice()));
            } else if class.bases.len() > 1 {
                // A direct definition on the first base precedes every later
                // base. Its own ancestors may still have different dispatch.
                if let Some((first, parent)) = first_definer(facts, id, class, method, cache) {
                    incomplete.push((&first.file, parent.bases.as_slice()));
                    incomplete.push((&id.file, &class.bases[1..]));
                } else {
                    incomplete.push((&id.file, class.bases.as_slice()));
                }
            }
            continue;
        };
        let dispatch = resolve_method(facts, id, method, cache);
        for base in order.into_iter().skip(1).filter(|base| !is_object(base)) {
            if intercepted.contains(id) || resolve_method(facts, &base, method, cache) != dispatch {
                changed.insert(base);
            }
        }
    }

    // A failed C3 order loses precedence, not the known ancestry. Walk each
    // reachable class once, even for cycles or overlapping incomplete chains.
    let mut visited = BTreeSet::new();
    while let Some((file, bases)) = incomplete.pop() {
        for base in bases {
            let Some(parent) = resolve_type(facts, file, base) else {
                continue;
            };
            let Some((id, ancestor)) = facts.python_methods.classes.get_key_value(&parent) else {
                continue;
            };
            if visited.insert(id) {
                incomplete.push((&id.file, &ancestor.bases[..]));
            }
        }
    }
    changed.extend(visited.into_iter().cloned());
    changed
}
