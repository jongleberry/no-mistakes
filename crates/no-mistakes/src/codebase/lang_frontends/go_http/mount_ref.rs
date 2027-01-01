#[expect(
    clippy::too_many_arguments,
    reason = "Propagates shared Go route walker state"
)]
fn mount_call_ref(
    call_ref: RouterCallRef,
    child: RouterState,
    owner: Option<String>,
    parent_rel: Option<&(String, Option<String>)>,
    source: &str,
    helpers: &HashMap<String, GoHelper<'_>>,
    depth: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
) {
    if !sink.inlining {
        let call_idx = super::link::record_mount_call(&call_ref, child.clone(), sink);
        if let Some((root, Some(rel))) = parent_rel {
            record_mounted_local_mount_call(call_idx, root, rel, sink);
        }
    }
    for (idx, branch) in child.branches().into_iter().enumerate() {
        let save_parent = (idx == 0).then_some(parent_rel).flatten();
        mount_call_ref_branch(
            &call_ref,
            branch,
            owner.clone(),
            save_parent,
            source,
            helpers,
            depth,
            sink,
            out,
        );
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Propagates shared Go route walker state"
)]
fn mount_call_ref_branch(
    call_ref: &RouterCallRef,
    child: RouterState,
    owner: Option<String>,
    save_parent: Option<&(String, Option<String>)>,
    source: &str,
    helpers: &HashMap<String, GoHelper<'_>>,
    depth: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
) {
    let Some(full_prefix) = child.prefix() else {
        return;
    };
    if call_ref.pkg.is_some() || call_ref.receiver_type.is_some() || depth >= 4 {
        return;
    }
    let Some(helper) = helpers
        .get(&call_ref.name)
        .filter(|h| h.returns_router && !h.unknown_return)
    else {
        return;
    };
    let key = (None, call_ref.name.clone());
    if sink.caller.as_ref() == Some(&key) || !sink.active.insert(key.clone()) {
        return;
    }
    sink.mounted.insert(key.clone());
    let (mut sub_out, mut sub_env) = (Vec::new(), HashMap::new());
    let prev = std::mem::take(&mut sink.owners);
    let prev_inlining = std::mem::replace(&mut sink.inlining, true);
    let scope = (
        std::mem::take(&mut sink.mounted_locals),
        std::mem::take(&mut sink.mounted_local_calls),
        std::mem::take(&mut sink.mounted_local_parents),
        std::mem::take(&mut sink.owner_aliases),
        std::mem::replace(&mut sink.require_owner_alias, false),
    );
    visit_node(
        helper.body,
        source,
        helpers,
        &mut sub_env,
        depth + 1,
        sink,
        &mut sub_out,
    );
    (
        sink.mounted_locals,
        sink.mounted_local_calls,
        sink.mounted_local_parents,
        sink.owner_aliases,
        sink.require_owner_alias,
    ) = scope;
    sink.inlining = prev_inlining;
    sink.owners = prev;
    sink.active.remove(&key);
    for mut r in sub_out {
        if let Some((root, Some(rel))) = save_parent {
            save_mounted_route_to_root(root, rel, r.clone(), sink);
        }
        r.path = join_route_prefix(full_prefix, &r.path);
        out.push(r);
        sink.owners.push((owner.clone(), child.slot()));
    }
}
