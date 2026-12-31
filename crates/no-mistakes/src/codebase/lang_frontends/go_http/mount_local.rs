fn finish_mount(
    sub_name: &str,
    child: RouterState,
    already_mounted: bool,
    env: &mut HashMap<String, RouterState>,
    sink: &mut WalkSink,
) {
    super::mounted::replay_mounted_local_calls(sub_name, &child, already_mounted, sink);
    let next = if already_mounted {
        env.remove(sub_name)
            .map_or(child.clone(), |prev| prev.combine(child))
    } else {
        child
    };
    env.insert(sub_name.to_owned(), next);
}

fn mount_local(
    sub_name: &str,
    child: RouterState,
    owner: Option<String>,
    env: &mut HashMap<String, RouterState>,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
    line: usize,
) {
    for branch in child.branches() {
        mount_local_branch(sub_name, branch, owner.clone(), env, sink, out, line);
    }
}

fn mount_local_branch(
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
        let (routes, already_mounted) =
            if let Some(saved) = sink.mounted_locals.get(sub_name).cloned() {
                let collected = saved
                    .into_iter()
                    .map(|raw| {
                        let emitted = match suffix {
                            Some(p) => NativeRouteFact {
                                path: join_route_prefix(p, &raw.path),
                                ..raw
                            },
                            None => raw,
                        };
                        out.push(emitted.clone());
                        sink.owners.push((owner.clone(), None));
                        emitted
                    })
                    .collect();
                (collected, true)
            } else {
                let mut collected = Vec::new();
                let mut originals = Vec::new();
                for (route, (route_owner, slot)) in out.iter_mut().zip(sink.owners.iter_mut()) {
                    if route_owner.as_deref() == Some(sub_name) {
                        originals.push(route.clone());
                        if let Some(p) = suffix {
                            route.path = join_route_prefix(p, &route.path);
                            *route_owner = owner.clone();
                            *slot = None;
                        }
                        collected.push(route.clone());
                    }
                }
                if !originals.is_empty() || env.get(sub_name).is_some_and(RouterState::is_router) {
                    sink.mounted_locals.insert(sub_name.to_owned(), originals);
                }
                (collected, false)
            };
        if suffix.is_some() || already_mounted || sink.mounted_locals.contains_key(sub_name) {
            finish_mount(sub_name, child, already_mounted, env, sink);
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
        finish_mount(sub_name, child, true, env, sink);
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
        finish_mount(sub_name, child, false, env, sink);
        return;
    }
    match env.get(sub_name) {
        Some(
            RouterState::Prefix(_)
            | RouterState::PartialGroup(_)
            | RouterState::Returned(_, ReturnedKind::Known(_)),
        ) => {
            sink.mounted_locals.insert(sub_name.to_owned(), Vec::new());
            finish_mount(sub_name, child, false, env, sink);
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
