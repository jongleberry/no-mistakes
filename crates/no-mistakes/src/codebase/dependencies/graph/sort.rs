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
    match n {
        NodeId::File(p) => p.display().to_string(),
        NodeId::Symbol { file, symbol, .. } => format!("{}#{symbol}", file.display()),
        NodeId::Module(specifier) => format!("module:{specifier}"),
        NodeId::QueueJob { queue_file, job } => format!("{}#{job}", queue_file.display()),
        NodeId::WorkflowJob { workflow_file, job } => {
            format!("{}#job:{job}", workflow_file.display())
        }
        NodeId::WorkflowStep {
            workflow_file,
            job,
            step,
        } => format!("{}#job:{job}/step:{step}", workflow_file.display()),
        NodeId::TrpcProcedure {
            router_file,
            procedure,
        } => format!("{}#procedure:{procedure}", router_file.display()),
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

fn path_cow(path: &Path) -> std::borrow::Cow<'_, str> {
    match path.to_str() {
        Some(s) => std::borrow::Cow::Borrowed(s),
        None => std::borrow::Cow::Owned(path.display().to_string()),
    }
}

fn node_sort_parts<'a>(
    n: &'a NodeId,
    step_buf: &'a mut [u8; 32],
) -> [std::borrow::Cow<'a, str>; 4] {
    match n {
        NodeId::File(path) => [path_cow(path), "".into(), "".into(), "".into()],
        NodeId::Symbol { file, symbol, .. } => [
            path_cow(file),
            "#".into(),
            std::borrow::Cow::Borrowed(symbol.as_ref()),
            "".into(),
        ],
        NodeId::Module(specifier) => [
            "module:".into(),
            std::borrow::Cow::Borrowed(specifier.as_ref()),
            "".into(),
            "".into(),
        ],
        NodeId::QueueJob { queue_file, job } => [
            path_cow(queue_file),
            "#".into(),
            std::borrow::Cow::Borrowed(job.as_ref()),
            "".into(),
        ],
        NodeId::WorkflowJob { workflow_file, job } => [
            path_cow(workflow_file),
            "#job:".into(),
            std::borrow::Cow::Borrowed(job.as_ref()),
            "".into(),
        ],
        NodeId::WorkflowStep {
            workflow_file,
            job,
            step,
        } => [
            path_cow(workflow_file),
            "#job:".into(),
            std::borrow::Cow::Borrowed(job.as_ref()),
            std::borrow::Cow::Borrowed(write_step_suffix(*step, step_buf)),
        ],
        NodeId::TrpcProcedure {
            router_file,
            procedure,
        } => [
            path_cow(router_file),
            "#procedure:".into(),
            std::borrow::Cow::Borrowed(procedure.as_ref()),
            "".into(),
        ],
    }
}

fn write_step_suffix(step: usize, buf: &mut [u8; 32]) -> &str {
    const PREFIX: &[u8] = b"/step:";
    buf[..PREFIX.len()].copy_from_slice(PREFIX);
    let digit_len = write_decimal(step, &mut buf[PREFIX.len()..]);
    std::str::from_utf8(&buf[..PREFIX.len() + digit_len]).expect("step suffix is ASCII")
}

fn write_decimal(mut value: usize, buf: &mut [u8]) -> usize {
    let mut digits = [0u8; 20];
    let mut start = digits.len();
    loop {
        start -= 1;
        digits[start] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    let written = &digits[start..];
    buf[..written.len()].copy_from_slice(written);
    written.len()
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
