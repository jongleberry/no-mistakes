fn add_via_kind_to(via: &mut Vec<EdgeKind>, kind: EdgeKind) {
    if !via.contains(&kind) {
        via.push(kind);
        via.sort_by_key(|k| k.sort_key());
    }
}

fn add_via_kind(entry: &mut NodeEntry, kind: EdgeKind) {
    add_via_kind_to(&mut entry.via, kind);
}

include!("sort_key.rs");

/// Display-key collisions, including distinct non-UTF-8 paths that collapse
/// to the same `to_string_lossy` string, keep historical `NodeId` order.
fn adjacency_sort_key(n: &NodeId, kind: EdgeKind) -> (NodeSortKey, NodeId, (u8, u8)) {
    (cached_node_sort_key(n), n.clone(), kind.sort_key())
}

#[cfg(feature = "test-instrumentation")]
thread_local! {
    static DISPLAY_KEYS_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn cached_node_sort_key(n: &NodeId) -> NodeSortKey {
    #[cfg(feature = "test-instrumentation")]
    DISPLAY_KEYS_BUILT.with(|count| count.set(count.get() + 1));
    match n {
        NodeId::File(path) => NodeSortKey::new(Some(path.clone_arc()), "", None, None),
        NodeId::Symbol { file, symbol, .. } => {
            NodeSortKey::new(Some(file.clone_arc()), "#", Some(symbol.clone_arc()), None)
        }
        NodeId::Module(specifier) => {
            NodeSortKey::new(None, "module:", Some(specifier.clone_arc()), None)
        }
        NodeId::QueueJob {
            queue_file,
            job,
            queue,
        } => NodeSortKey::new(
            Some(queue_file.clone_arc()),
            "#",
            Some(match queue {
                Some(queue) => Arc::from(&*queue_job_label(Some(queue), job)),
                None => job.clone_arc(),
            }),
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
