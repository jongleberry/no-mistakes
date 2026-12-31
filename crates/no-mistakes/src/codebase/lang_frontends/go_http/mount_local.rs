fn finish_mount(
    sub_name: &str,
    child: RouterState,
    already_mounted: bool,
    parent_rel: Option<&(String, Option<String>)>,
    raw_routes: &[NativeRouteFact],
    env: &mut HashMap<String, RouterState>,
    sink: &mut WalkSink,
) {
    if let Some((parent_root, Some(parent_prefix))) = parent_rel {
        super::mounted_scope::link_mounted_child(
            sub_name,
            parent_root,
            parent_prefix,
            raw_routes,
            sink,
        );
    }
    super::mounted_scope::replay_mounted_local_calls(sub_name, &child, already_mounted, sink);
    let next = if already_mounted {
        env.remove(sub_name)
            .map_or(child.clone(), |prev| prev.combine(child))
    } else {
        child
    };
    env.insert(sub_name.to_owned(), next);
}

#[expect(
    clippy::too_many_arguments,
    reason = "Propagates shared Go route walker state"
)]
fn mount_local(
    sub_name: &str,
    child: RouterState,
    owner: Option<String>,
    parent_rel: Option<&(String, Option<String>)>,
    env: &mut HashMap<String, RouterState>,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
    line: usize,
) {
    for (idx, branch) in child.branches().into_iter().enumerate() {
        let save_parent = (idx == 0).then_some(parent_rel).flatten();
        mount_local_branch(
            sub_name,
            branch,
            owner.clone(),
            save_parent,
            env,
            sink,
            out,
            line,
        );
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Propagates shared Go route walker state"
)]
fn mount_local_branch(
    sub_name: &str,
    child: RouterState,
    owner: Option<String>,
    parent_rel: Option<&(String, Option<String>)>,
    env: &mut HashMap<String, RouterState>,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
    line: usize,
) {
    let Some(full_prefix) = child.prefix() else {
        let suffix = child.tainted_suffix().filter(|s| !s.is_empty());
        let (routes, raw_routes, already_mounted) =
            if let Some(saved) = sink.mounted_locals.get(sub_name).cloned() {
                let collected = saved
                    .iter()
                    .map(|raw| {
                        let emitted = match suffix {
                            Some(p) => NativeRouteFact {
                                path: join_route_prefix(p, &raw.path),
                                ..raw.clone()
                            },
                            None => raw.clone(),
                        };
                        out.push(emitted.clone());
                        sink.owners.push((owner.clone(), None));
                        emitted
                    })
                    .collect();
                (collected, saved, true)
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
                    sink.mounted_locals
                        .insert(sub_name.to_owned(), originals.clone());
                }
                (collected, originals, false)
            };
        if suffix.is_some() || already_mounted || sink.mounted_locals.contains_key(sub_name) {
            finish_mount(
                sub_name,
                child,
                already_mounted,
                parent_rel,
                &raw_routes,
                env,
                sink,
            );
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
        for raw in &saved {
            out.push(NativeRouteFact {
                path: join_route_prefix(full_prefix, &raw.path),
                ..raw.clone()
            });
            sink.owners.push((owner.clone(), child.slot()));
        }
        finish_mount(sub_name, child, true, parent_rel, &saved, env, sink);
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
        sink.mounted_locals
            .insert(sub_name.to_owned(), originals.clone());
        finish_mount(sub_name, child, false, parent_rel, &originals, env, sink);
        return;
    }
    match env.get(sub_name) {
        Some(
            RouterState::Prefix(_)
            | RouterState::PartialGroup(_)
            | RouterState::Returned(_, ReturnedKind::Known(_)),
        ) => {
            sink.mounted_locals.insert(sub_name.to_owned(), Vec::new());
            finish_mount(sub_name, child, false, parent_rel, &[], env, sink);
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
