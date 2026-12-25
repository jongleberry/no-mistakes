use super::super::*;

/// Historical formatted sort key. Test oracle for `cached_node_sort_key`.
pub(super) fn node_sort_key(n: &NodeId) -> String {
    use no_mistakes_invocation::RepoPath;
    match n {
        NodeId::File(p) => RepoPath::slash_portable_display(p),
        NodeId::Symbol { file, symbol, .. } => {
            format!("{}#{symbol}", RepoPath::slash_portable_display(file))
        }
        NodeId::Module(specifier) => format!("module:{specifier}"),
        NodeId::QueueJob {
            queue_file,
            job,
            queue,
        } => {
            let label = queue_job_label(queue.as_deref(), job);
            format!("{}#{label}", RepoPath::slash_portable_display(queue_file))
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

fn node_sort_table() -> [NodeId; 13] {
    [
        NodeId::file("/repo/a.ts"),
        NodeId::symbol("/repo/a.ts", "z"),
        NodeId::symbol("/repo/a.ts", "job"),
        NodeId::queue_job("/repo/a.ts", "job"),
        NodeId::queue_job("/repo/source", "job"),
        NodeId::file("/repo/source#job"),
        NodeId::workflow_job("/repo/a.ts", "build"),
        NodeId::workflow_step("/repo/a.ts", "build", 2),
        NodeId::workflow_step("/repo/a.ts", "build", 10),
        NodeId::trpc_procedure("/repo/a.ts", "user.get"),
        NodeId::Module("pkg".into()),
        NodeId::Module("other".into()),
        NodeId::file("module:pkg"),
    ]
}

#[test]
fn workflow_step_decimal_suffix_matches_formatted_string_order() {
    // Decimal digits must compare as the formatted "/step:{n}" string
    // (`/step:10` < `/step:2`), not as integers.
    let steps = [0, 1, 2, 9, 10, 11, 99, 100, 101, usize::MAX];
    let nodes: Vec<_> = steps
        .into_iter()
        .map(|step| NodeId::workflow_step("/repo/a.ts", "build", step))
        .collect();
    for left in &nodes {
        for right in &nodes {
            assert_eq!(
                cached_node_sort_key(left).cmp(&cached_node_sort_key(right)),
                node_sort_key(left).cmp(&node_sort_key(right)),
                "cached step suffix mismatch for {left:?} vs {right:?}"
            );
        }
    }
}

#[test]
fn cached_node_sort_key_matches_formatted_string_order() {
    let nodes = node_sort_table();
    for left in &nodes {
        for right in &nodes {
            assert_eq!(
                cached_node_sort_key(left).cmp(&cached_node_sort_key(right)),
                node_sort_key(left).cmp(&node_sort_key(right)),
                "cached sort key mismatch for {left:?} vs {right:?}"
            );
            assert_eq!(
                cached_node_sort_key(left) == cached_node_sort_key(right),
                node_sort_key(left) == node_sort_key(right),
                "cached sort key eq mismatch for {left:?} vs {right:?}"
            );
            assert_eq!(
                cached_node_sort_key(left).partial_cmp(&cached_node_sort_key(right)),
                Some(node_sort_key(left).cmp(&node_sort_key(right))),
                "cached sort key partial_cmp mismatch for {left:?} vs {right:?}"
            );
        }
    }
}

#[cfg(unix)]
#[test]
fn cached_node_sort_key_matches_lossy_order_for_non_utf8_paths() {
    // Raw `as_encoded_bytes` would reverse these (0x80 < 0xC2), but the
    // historical comparator used `to_string_lossy` (U+0080 < U+FFFD).
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    use std::path::PathBuf;

    let invalid = NodeId::file(PathBuf::from(OsString::from_vec(vec![0x80])));
    let latin1_control = NodeId::file(PathBuf::from("\u{0080}"));
    assert_eq!(
        cached_node_sort_key(&invalid).cmp(&cached_node_sort_key(&latin1_control)),
        node_sort_key(&invalid).cmp(&node_sort_key(&latin1_control)),
    );
    assert_eq!(
        cached_node_sort_key(&invalid).cmp(&cached_node_sort_key(&latin1_control)),
        std::cmp::Ordering::Greater,
        "lossy U+FFFD must sort after UTF-8 U+0080"
    );
}

#[test]
fn flatten_source_cached_key_matches_formatted_order() {
    let nodes = node_sort_table();
    let mut cached = nodes.to_vec();
    cached.sort_by_cached_key(|node| (cached_node_sort_key(node), node.clone()));
    let mut formatted = nodes.to_vec();
    formatted.sort_by(|left, right| {
        node_sort_key(left)
            .cmp(&node_sort_key(right))
            .then_with(|| left.cmp(right))
    });
    assert_eq!(cached, formatted);
}

#[test]
fn cached_adjacency_sort_matches_formatted_node_id_key() {
    let kinds = [EdgeKind::Import, EdgeKind::Selector, EdgeKind::WorkflowStep];
    let mut pairs = Vec::new();
    for node in node_sort_table() {
        for kind in kinds {
            pairs.push((node.clone(), kind));
        }
    }
    let mut cached = pairs.clone();
    cached.sort_by_cached_key(|(n, k)| adjacency_sort_key(n, *k));
    let mut formatted = pairs;
    formatted.sort_by_cached_key(|(n, k)| (node_sort_key(n), n.clone(), k.sort_key()));
    assert_eq!(cached, formatted);
}

#[cfg(unix)]
#[test]
fn adjacency_sort_tie_breaks_lossy_path_collisions_by_node_id() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    use std::path::PathBuf;

    let left = NodeId::file(PathBuf::from(OsString::from_vec(vec![0x80])));
    let right = NodeId::file(PathBuf::from(OsString::from_vec(vec![0x81])));
    assert_eq!(node_sort_key(&left), node_sort_key(&right));
    let mut cached = vec![
        (right.clone(), EdgeKind::Import),
        (left.clone(), EdgeKind::Import),
    ];
    cached.sort_by_cached_key(|(n, k)| adjacency_sort_key(n, *k));
    assert_eq!(
        cached,
        vec![(left, EdgeKind::Import), (right, EdgeKind::Import)]
    );
}

#[test]
fn portable_slash_sort_keys_preserve_node_order() {
    let backslash = NodeId::file(r"repo\a.ts");
    let forward = NodeId::file("repo/a.ts");
    let after_slash = NodeId::file("repo0.ts");
    let expected = [
        NodeId::file("/repo/a.ts"),
        NodeId::workflow_job("/repo/a.ts", "build"),
        NodeId::workflow_step("/repo/a.ts", "build", 10),
        NodeId::workflow_step("/repo/a.ts", "build", 2),
        NodeId::trpc_procedure("/repo/a.ts", "user.get"),
        NodeId::symbol("/repo/a.ts", "z"),
        NodeId::file("/repo/source#job"),
        NodeId::Module("other".into()),
        NodeId::Module("pkg".into()),
    ];
    let mut reversed = expected.to_vec();
    reversed.reverse();
    let mut via_cached = reversed;
    via_cached.sort_by_cached_key(cached_node_sort_key);
    assert_eq!(via_cached, expected);
    assert_eq!(node_sort_key(&backslash), "repo/a.ts");
    assert_eq!(
        cached_node_sort_key(&backslash),
        cached_node_sort_key(&forward)
    );
    assert_eq!(
        cached_node_sort_key(&backslash).cmp(&cached_node_sort_key(&after_slash)),
        std::cmp::Ordering::Less
    );
}

#[test]
fn precomputed_edge_order_matches_formatted_node_order() {
    let pairs = vec![
        (NodeId::file("repo0.ts"), EdgeKind::Import),
        (NodeId::file(r"repo\b.ts"), EdgeKind::Selector),
        (NodeId::file(r"repo\a.ts"), EdgeKind::WorkflowStep),
        (NodeId::file("repo/a.ts"), EdgeKind::Import),
    ];
    let mut precomputed = pairs.clone();
    precomputed.sort_by_cached_key(|(node, kind)| (cached_node_sort_key(node), kind.sort_key()));
    let mut oracle = pairs;
    oracle.sort_by(|(left_node, left_kind), (right_node, right_kind)| {
        node_sort_key(left_node)
            .cmp(&node_sort_key(right_node))
            .then_with(|| left_kind.sort_key().cmp(&right_kind.sort_key()))
    });
    assert_eq!(precomputed, oracle);
}

#[test]
#[cfg(feature = "test-instrumentation")]
fn adjacency_display_keys_are_only_built_for_nonportable_or_mixed_lists() {
    use no_mistakes_invocation::platform::path::path_from_os_bytes_strict;

    // Keep the thread-local count on the worker that normalizes the list.
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap();
    let mut cases = vec![
        (NodeId::file("a/b"), 0),
        (NodeId::File(FileNode::new(Arc::from(Path::new(r"a\b")))), 6),
        (NodeId::Module("b".into()), 6),
    ];
    if let Some(path) = path_from_os_bytes_strict(b"a\x80") {
        cases.push((NodeId::file(path), 6));
    }
    for (node, expected_keys) in cases {
        let mut expected = vec![
            (node.clone(), EdgeKind::Import),
            (NodeId::file("a.b"), EdgeKind::Import),
            (NodeId::file("a-b"), EdgeKind::Import),
            (NodeId::file("a0"), EdgeKind::Import),
            (NodeId::file("a\u{0080}"), EdgeKind::Import),
            (NodeId::file("z"), EdgeKind::Import),
        ];
        let source = NodeId::file("source");
        let mut forward = EdgeMap::default();
        forward.insert(source.clone(), expected.clone());
        expected.sort_by_cached_key(|(node, kind)| adjacency_sort_key(node, *kind));

        let built = pool.install(|| {
            DISPLAY_KEYS_BUILT.set(0);
            sort_adjacency_lists(&mut forward, &mut EdgeMap::default());
            DISPLAY_KEYS_BUILT.get()
        });
        assert_eq!(forward[&source], expected, "{node:?}");
        assert_eq!(built, expected_keys, "{node:?}");
    }
}
