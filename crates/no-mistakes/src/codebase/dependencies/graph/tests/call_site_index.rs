#[test]
fn call_site_membership_uses_the_sorted_file_index() {
    let roots = include_str!("../edge_calls/roots.rs");
    let finish = include_str!("../builder_core/finish.rs");
    let sites = include_str!("../edge_calls/site_index.rs");
    assert!(
        sites.contains("fn index_sorted_call_sites_by_file("),
        "sorted call sites must be grouped once by file"
    );
    assert!(
        finish.contains("index_sorted_call_sites_by_file(&resolved_call_sites)"),
        "graph finish must build the per-file call-site index after sorting"
    );
    assert!(
        roots.contains("self.call_sites_by_file.contains_key(file)"),
        "has_call_site_in_file must probe the per-file index"
    );
    assert!(
        !roots.contains("site.file == file"),
        "has_call_site_in_file must not scan the whole-repo site list"
    );
}

#[test]
fn callable_nodes_group_scope_ids_once_per_file() {
    let finish = include_str!("../builder_core/finish.rs");
    let nodes = include_str!("../builder_core/callable_nodes.rs");
    assert!(
        finish.contains("builder_core_callable_nodes::file_callable_nodes(files, facts, &call_interner)"),
        "graph finish must use the shared callable-node collector"
    );
    assert!(
        nodes.contains("ids_by_scope.entry(scope.as_str()).or_default().push(*id)"),
        "callable_scope_ids must be grouped once per file"
    );
    assert!(
        !nodes.contains("candidate == scope"),
        "callable-node collection must not rescan callable_scope_ids per display scope"
    );
}

#[test]
fn callable_node_lookup_uses_the_per_file_scope_index() {
    let collection = include_str!("../edge_calls/call_site_resolution.rs");
    // `finish`, which turns a resolved target into the call edge, lives here.
    let finish = include_str!("../edge_calls/call_site_namespace.rs");
    let types = include_str!("../edge_calls/types.rs");
    let helpers = include_str!("../edge_calls/index_build.rs");
    assert!(
        helpers.contains("fn index_scope_ids_by_display("),
        "callable_scope_ids must be grouped once by display scope"
    );
    assert!(
        finish.contains("graph_call_target_node(")
            && types.contains("index.unique_scope_id(scope)"),
        "call edges must look up the pre-indexed unique scope id"
    );
    assert!(
        !collection.contains("callable_scope_ids")
            && !finish.contains("callable_scope_ids")
            && !types.contains("callable_scope_ids"),
        "callable_node_for_call must not scan callable_scope_ids per call"
    );
}

#[test]
fn unique_scope_id_is_none_when_display_names_collide() {
    use crate::codebase::dependencies::extract::CallableId;

    let facts = crate::codebase::ts_source::facts::TsFileFacts {
        callable_scope_ids: vec![
            (CallableId(1), "run".to_string()),
            (CallableId(2), "run".to_string()),
            (CallableId(3), "other".to_string()),
        ],
        ..Default::default()
    };
    let index = CallableFileIndex::from_facts(&facts);
    assert_eq!(index.unique_scope_id("other"), Some(CallableId(3)));
    assert_eq!(index.unique_scope_id("run"), None);
    assert_eq!(index.unique_scope_id("missing"), None);
}

fn test_call_site(file: &str) -> ResolvedCallSite {
    ResolvedCallSite {
        extras: None,
        target_node: None,
        file: std::sync::Arc::from(std::path::Path::new(file)),
        caller: None,
        caller_id: None,
        line: 1,
        offset: 0,
        invocation: crate::codebase::dependencies::extract::InvocationKind::Call,
        source_callee: std::sync::Arc::from("f"),
        target: ResolvedCallTarget::Unknown,
    }
}

#[test]
fn sorted_call_site_index_groups_adjacent_files() {
    let sites = vec![
        test_call_site("/a.ts"),
        test_call_site("/a.ts"),
        test_call_site("/b.ts"),
    ];
    let index = index_sorted_call_sites_by_file(&sites);
    assert_eq!(
        index.get(std::path::Path::new("/a.ts")).cloned(),
        Some(0..2)
    );
    assert_eq!(
        index.get(std::path::Path::new("/b.ts")).cloned(),
        Some(2..3)
    );
    assert!(index_sorted_call_sites_by_file(&[]).is_empty());
}

#[test]
fn call_sites_in_file_returns_empty_for_unknown_paths() {
    let graph = crate::codebase::dependencies::graph::test_support::from_raw_maps(
        std::path::PathBuf::from("/root"),
        Default::default(),
        Default::default(),
    );
    assert!(graph
        .call_sites_in_file(std::path::Path::new("/missing.ts"))
        .is_empty());
}

#[cfg(feature = "test-instrumentation")]
#[test]
fn criterion_adapters_exercise_indexed_construction() {
    use crate::codebase::dependencies::extract::{CallableAlias, CallableId};

    let facts = crate::codebase::ts_source::facts::TsFileFacts {
        callable_bindings: vec![(0, "run".to_string(), CallableId(1))],
        callable_aliases: vec![CallableAlias {
            scope: None,
            scope_id: None,
            local: "alias".to_string(),
            target: "run".to_string(),
            binding_scope: 0,
            declared_at: 0,
            invalidated_at: None,
        }],
        ..Default::default()
    };
    assert!(benchmark_construct_callable_file_index(&facts) >= 2);
    assert_eq!(benchmark_probe_call_site_files(8), 8);
}

#[test]
fn resolved_call_site_sort_preserves_stable_occurrence_order() {
    let mut sites = Vec::new();
    for (id, (path, offset, line, caller, callee)) in [
        ("/a.ts", 0, 1, None, "f"),
        ("/a/b.ts", 2, 1, None, "f"),
        ("/a/b.ts", 1, 2, None, "f"),
        ("/a/b.ts", 1, 1, Some("g"), "f"),
        ("/a/b.ts", 1, 1, None, "z"),
        ("/a/b.ts", 1, 1, None, "f"),
        ("/a/./b.ts", 1, 1, None, "f"),
        ("/a/b.ts", 1, 1, None, "f"),
        ("/z.ts", 0, 1, None, "f"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut site = test_call_site(path);
        site.offset = offset;
        site.line = line;
        site.caller = caller.map(std::sync::Arc::from);
        site.source_callee = std::sync::Arc::from(callee);
        site.target = ResolvedCallTarget::Global { name: std::sync::Arc::from(id.to_string()) };
        sites.push(site);
    }
    let mut expected = sites.clone();
    expected.sort_by(|a, b| {
        (&a.file, a.offset, a.line, &a.caller, &a.source_callee)
            .cmp(&(&b.file, b.offset, b.line, &b.caller, &b.source_callee))
    });
    sort_resolved_call_sites(&mut sites);
    assert_eq!(sites, expected);
    sort_resolved_call_sites(&mut sites);
    assert_eq!(sites, expected);
    sort_resolved_call_sites(&mut []);
}

thread_local! {
    static CALL_SITE_SWAPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(super) fn record_call_site_swap() {
    CALL_SITE_SWAPS.set(CALL_SITE_SWAPS.get() + 1);
}

#[test]
fn resolved_call_site_sort_moves_only_misplaced_payloads_and_skips_sorted_scratch() {
    let mut sites: Vec<_> = (0..1024)
        .map(|offset| {
            let mut site = test_call_site("/a.ts");
            site.offset = offset;
            site
        })
        .collect();
    sites.swap(17, 999);
    CALL_SITE_SWAPS.set(0);
    sort_resolved_call_sites(&mut sites);
    assert_eq!(CALL_SITE_SWAPS.get(), 1);
    assert!(sites.iter().enumerate().all(|(i, site)| site.offset as usize == i));

    CALL_SITE_SWAPS.set(0);
    let (_, allocations) = crate::test_support::allocations::observe(|| {
        sort_resolved_call_sites(&mut sites);
    });
    assert_eq!(allocations, 0);
    assert_eq!(CALL_SITE_SWAPS.get(), 0);
}

#[test]
fn only_unchanged_runtime_calls_report_a_base_index() {
    let file = "/repo/component.mts";
    let site = |name: &str| ResolvedCallSite {
        caller: Some(name.into()),
        ..test_call_site(file)
    };
    let graph = crate::codebase::dependencies::graph::test_support::from_raw_maps(
        std::path::PathBuf::from("/repo"),
        Default::default(),
        Default::default(),
    )
    .with_sorted_call_sites(vec![site("one"), site("cut"), site("via"), site("four")]);
    let mut runtime = crate::codebase::dependencies::graph::TestRuntimeCalls::default();
    runtime.sites.insert(1, vec![]);
    runtime.sites.insert(2, vec![site("two"), site("three")]);
    let actual = runtime
        .effective_sites_with_base(&graph)
        .map(|(index, call)| (index, call.caller.as_deref().unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        actual,
        [(Some(0), "one"), (None, "two"), (None, "three"), (Some(3), "four")]
    );
    assert_eq!(
        runtime
            .effective_sites(&graph)
            .map(|call| call.caller.as_deref().unwrap())
            .collect::<Vec<_>>(),
        ["one", "two", "three", "four"]
    );
}

#[test]
fn resolved_call_site_and_target_stay_compact_and_share_interned_paths() {
    assert!(std::mem::size_of::<ResolvedCallSite>() <= 160);
    assert!(std::mem::size_of::<ResolvedCallTarget>() <= 64);

    let mut site = test_call_site("/repo/a.ts");
    assert!(site.extras.is_none());
    site.extras_mut()
        .returned_from
        .push((std::sync::Arc::from("mod"), std::sync::Arc::from("fn")));
    assert!(site.extras.is_some());
    assert_eq!(site.returned_from().len(), 1);
    site.clear_all_extras();
    site.shrink_extras();
    assert!(site.extras.is_none());

    let interner = PathInterner::new();
    let p1 = interner.intern_path("/repo/shared.ts");
    let p2 = interner.intern_path("/repo/shared.ts");
    assert!(std::sync::Arc::ptr_eq(&p1, &p2));
}
