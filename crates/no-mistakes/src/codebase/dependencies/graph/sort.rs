fn add_via_kind_to(via: &mut Vec<EdgeKind>, kind: EdgeKind) {
    if !via.contains(&kind) {
        via.push(kind);
        via.sort_by_key(|k| k.sort_key());
    }
}

fn add_via_kind(entry: &mut NodeEntry, kind: EdgeKind) {
    add_via_kind_to(&mut entry.via, kind);
}

/// Historical formatted sort key. Test oracle for `cached_node_sort_key`.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "Test oracle for cached sort keys.")
)]
fn node_sort_key(n: &NodeId) -> String {
    use no_mistakes_invocation::RepoPath;
    match n {
        NodeId::File(p) => RepoPath::slash_portable_display(p),
        NodeId::Symbol { file, symbol, .. } => {
            format!("{}#{symbol}", RepoPath::slash_portable_display(file))
        }
        NodeId::Module(specifier) => format!("module:{specifier}"),
        NodeId::QueueJob { queue_file, job } => {
            format!("{}#{job}", RepoPath::slash_portable_display(queue_file))
        }
        NodeId::WorkflowJob { workflow_file, job } => {
            format!(
                "{}#job:{job}",
                RepoPath::slash_portable_display(workflow_file)
            )
        }
        NodeId::WorkflowStep {
            workflow_file,
            job,
            step,
        } => format!(
            "{}#job:{job}/step:{step}",
            RepoPath::slash_portable_display(workflow_file)
        ),
        NodeId::TrpcProcedure {
            router_file,
            procedure,
        } => format!(
            "{}#procedure:{procedure}",
            RepoPath::slash_portable_display(router_file)
        ),
    }
}

include!("sort_key.rs");

/// Display-key collisions, including distinct non-UTF-8 paths that collapse
/// to the same `to_string_lossy` string, keep historical `NodeId` order.
fn adjacency_sort_key(n: &NodeId, kind: EdgeKind) -> (NodeSortKey, NodeId, (u8, u8)) {
    (cached_node_sort_key(n), n.clone(), kind.sort_key())
}

fn cached_node_sort_key(n: &NodeId) -> NodeSortKey {
    match n {
        NodeId::File(path) => NodeSortKey::new(Some(path.clone_arc()), "", None, None),
        NodeId::Symbol { file, symbol, .. } => {
            NodeSortKey::new(Some(file.clone_arc()), "#", Some(symbol.clone_arc()), None)
        }
        NodeId::Module(specifier) => {
            NodeSortKey::new(None, "module:", Some(specifier.clone_arc()), None)
        }
        NodeId::QueueJob { queue_file, job } => NodeSortKey::new(
            Some(queue_file.clone_arc()),
            "#",
            Some(job.clone_arc()),
            None,
        ),
        NodeId::WorkflowJob { workflow_file, job } => NodeSortKey::new(
            Some(workflow_file.clone_arc()),
            "#job:",
            Some(job.clone_arc()),
            None,
        ),
        NodeId::WorkflowStep {
            workflow_file,
            job,
            step,
        } => NodeSortKey::new(
            Some(workflow_file.clone_arc()),
            "#job:",
            Some(job.clone_arc()),
            Some(*step),
        ),
        NodeId::TrpcProcedure {
            router_file,
            procedure,
        } => NodeSortKey::new(
            Some(router_file.clone_arc()),
            "#procedure:",
            Some(procedure.clone_arc()),
            None,
        ),
    }
}

fn cmp_node_sort_keys(left: &NodeId, right: &NodeId) -> std::cmp::Ordering {
    let mut left_step = [0u8; 32];
    let mut right_step = [0u8; 32];
    cmp_concatenated(
        &node_sort_parts(left, &mut left_step),
        &node_sort_parts(right, &mut right_step),
    )
}

fn node_sort_parts<'a>(
    n: &'a NodeId,
    step_buf: &'a mut [u8; 32],
) -> [std::borrow::Cow<'a, str>; 4] {
    use no_mistakes_invocation::RepoPath;
    use std::borrow::Cow;
    match n {
        NodeId::File(path) => [
            Cow::Owned(RepoPath::slash_portable_display(path)),
            "".into(),
            "".into(),
            "".into(),
        ],
        NodeId::Symbol { file, symbol, .. } => [
            Cow::Owned(RepoPath::slash_portable_display(file)),
            "#".into(),
            Cow::Borrowed(symbol.as_ref()),
            "".into(),
        ],
        NodeId::Module(specifier) => [
            "module:".into(),
            Cow::Borrowed(specifier.as_ref()),
            "".into(),
            "".into(),
        ],
        NodeId::QueueJob { queue_file, job } => [
            Cow::Owned(RepoPath::slash_portable_display(queue_file)),
            "#".into(),
            Cow::Borrowed(job.as_ref()),
            "".into(),
        ],
        NodeId::WorkflowJob { workflow_file, job } => [
            Cow::Owned(RepoPath::slash_portable_display(workflow_file)),
            "#job:".into(),
            Cow::Borrowed(job.as_ref()),
            "".into(),
        ],
        NodeId::WorkflowStep {
            workflow_file,
            job,
            step,
        } => [
            Cow::Owned(RepoPath::slash_portable_display(workflow_file)),
            "#job:".into(),
            Cow::Borrowed(job.as_ref()),
            Cow::Borrowed(write_step_suffix(*step, step_buf)),
        ],
        NodeId::TrpcProcedure {
            router_file,
            procedure,
        } => [
            Cow::Owned(RepoPath::slash_portable_display(router_file)),
            "#procedure:".into(),
            Cow::Borrowed(procedure.as_ref()),
            "".into(),
        ],
    }
}

fn cmp_concatenated(
    left: &[std::borrow::Cow<'_, str>; 4],
    right: &[std::borrow::Cow<'_, str>; 4],
) -> std::cmp::Ordering {
    cmp_concatenated_bytes(
        &[
            left[0].as_bytes(),
            left[1].as_bytes(),
            left[2].as_bytes(),
            left[3].as_bytes(),
        ],
        &[
            right[0].as_bytes(),
            right[1].as_bytes(),
            right[2].as_bytes(),
            right[3].as_bytes(),
        ],
    )
}
