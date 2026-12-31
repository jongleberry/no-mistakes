fn mount_local(
    sub_name: &str,
    child: RouterState,
    owner: Option<String>,
    env: &mut HashMap<String, RouterState>,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
    line: usize,
) {
    let Some(full_prefix) = child.prefix() else {
        let suffix = child.tainted_suffix().filter(|s| !s.is_empty());
        let routes = if let Some(saved) = sink.mounted_locals.get(sub_name).cloned() {
            saved
                .into_iter()
                .map(|raw| match suffix {
                    Some(p) => {
                        let prefixed = NativeRouteFact {
                            path: join_route_prefix(p, &raw.path),
                            ..raw
                        };
                        out.push(prefixed.clone());
                        sink.owners.push((owner.clone(), None));
                        prefixed
                    }
                    None => raw,
                })
                .collect()
        } else {
            let mut collected = Vec::new();
            for (route, (route_owner, slot)) in out.iter_mut().zip(sink.owners.iter_mut()) {
                if route_owner.as_deref() == Some(sub_name) {
                    if let Some(p) = suffix {
                        route.path = join_route_prefix(p, &route.path);
                        *route_owner = owner.clone();
                        *slot = None;
                    }
                    collected.push(route.clone());
                }
            }
            collected
        };
        if suffix.is_some() {
            env.insert(sub_name.to_owned(), child);
        }
        sink.local_gaps.push(GoLocalGap {
            line,
            message: format!(
                "Cannot resolve Go mount prefix on line {line}. Keeping the unmounted routes."
            ),
            routes,
        });
        return;
    };
    if let Some(saved) = sink.mounted_locals.get(sub_name).cloned() {
        for raw in saved {
            out.push(NativeRouteFact {
                path: join_route_prefix(full_prefix, &raw.path),
                ..raw
            });
            sink.owners.push((owner.clone(), child.slot()));
        }
        env.insert(sub_name.to_owned(), child);
        return;
    }
    let mut originals = Vec::new();
    for (route, (route_owner, slot)) in out.iter_mut().zip(sink.owners.iter_mut()) {
        if route_owner.as_deref() == Some(sub_name) {
            originals.push(route.clone());
            route.path = join_route_prefix(full_prefix, &route.path);
            *route_owner = owner.clone();
            *slot = child.slot();
        }
    }
    if !originals.is_empty() {
        sink.mounted_locals.insert(sub_name.to_owned(), originals);
        env.insert(sub_name.to_owned(), child);
        return;
    }
    match env.get(sub_name) {
        Some(
            RouterState::Prefix(_)
            | RouterState::PartialGroup(_)
            | RouterState::Returned(_, ReturnedKind::Known(_)),
        ) => {
            env.insert(sub_name.to_owned(), child);
        }
        _ => sink.local_gaps.push(GoLocalGap {
            line,
            message: format!(
                "Cannot resolve Go mount target `{sub_name}` on line {line}. Mounted route prefixes may be missing."
            ),
            routes: Vec::new(),
        }),
    }
}
