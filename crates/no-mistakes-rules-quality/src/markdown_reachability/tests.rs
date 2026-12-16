use super::*;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rules/markdown-reachability")
        .join(name)
}

#[test]
fn resolves_only_links_inside_root() {
    let root = Path::new("/repo");
    assert_eq!(
        graph::normalize_inside(root, &root.join("a/../b.md")),
        Some(root.join("b.md"))
    );
    assert_eq!(
        graph::normalize_inside(root, &root.join("../../b.md")),
        None
    );
    assert_eq!(
        graph::normalize_inside(Path::new(""), Path::new(".")),
        Some(PathBuf::new())
    );
    assert_eq!(
        graph::normalize_inside(Path::new(""), Path::new("/b.md")),
        None
    );
}

#[test]
fn exclude_roots_reject_empty_and_invalid_patterns() {
    let empty = super::exclude_roots(&Some(StringOrList::Many(Vec::new())));
    let Err(empty) = empty else {
        panic!("empty excludeRoots must fail");
    };
    assert!(empty
        .to_string()
        .contains("excludeRoots must contain non-empty glob patterns"));
    let blank = super::exclude_roots(&Some(StringOrList::One("  ".to_string())));
    let Err(blank) = blank else {
        panic!("blank excludeRoots must fail");
    };
    assert!(blank
        .to_string()
        .contains("excludeRoots must contain non-empty glob patterns"));
    let invalid = super::exclude_roots(&Some(StringOrList::One("docs/**[".to_string())));
    let Err(invalid) = invalid else {
        panic!("invalid excludeRoots glob must fail");
    };
    assert!(invalid
        .to_string()
        .contains("excludeRoots contains invalid glob"));
    let absent = super::exclude_roots(&None);
    let Ok(absent) = absent else {
        panic!("omitted excludeRoots must be accepted");
    };
    assert!(absent.is_empty());
}

#[test]
fn accepts_only_supported_depths() {
    assert_eq!(validate_max_depth(None).unwrap(), 2);
    assert_eq!(validate_max_depth(Some(1)).unwrap(), 1);
    assert!(validate_max_depth(Some(0)).is_err());
    assert_eq!(validate_max_depth(Some(3)).unwrap(), 3);
    assert!(validate_max_depth(Some(4)).is_err());
}

#[test]
fn baseline_finding_key_preserves_an_unresolvable_key() {
    let root = Path::new("/repo");
    let key = "../outside.md";
    assert_eq!(
        crate::markdown_scope::baseline_finding_key(root, &[root.join("docs")], key, RULE_ID,)
            .unwrap(),
        key
    );
}

#[test]
fn finding_keys_handle_windows_volumes_without_host_specific_path_parsing() {
    assert_eq!(
        crate::markdown_scope::finding_key(
            Path::new(r"C:\repo\docs"),
            Path::new(r"C:\repo\guides\..\guide.md"),
        ),
        "../guide.md"
    );
    assert_eq!(
        crate::markdown_scope::finding_key(
            Path::new(r"C:\repo"),
            Path::new(r"D:\external\docs\..\guide.md"),
        ),
        "D:/external/guide.md",
        "cross-volume paths are external absolute findings, not parent traversals"
    );
    assert_eq!(
        crate::markdown_scope::finding_key(
            Path::new(r"\\RequestHost\RequestShare\repo"),
            Path::new(r"\\ExternalHost\ExternalShare\docs\..\guide.md"),
        ),
        "//ExternalHost/ExternalShare/guide.md"
    );
    assert_eq!(
        crate::markdown_scope::finding_key(
            Path::new(r"\\HOST\Share\repo"),
            Path::new(r"\\host\share\guide.md"),
        ),
        "../guide.md",
        "UNC roots compare case-insensitively but preserve emitted spelling"
    );
}

#[test]
fn finding_keys_normalize_relative_malformed_and_parent_only_paths() {
    assert_eq!(
        crate::markdown_scope::finding_key(Path::new("/request"), Path::new("../relative.md"),),
        "../relative.md"
    );
    assert_eq!(
        crate::markdown_scope::finding_key(Path::new("request"), Path::new("//server")),
        "/server",
        "an incomplete UNC prefix falls back to a normalized POSIX path"
    );
    assert_eq!(
        crate::markdown_scope::finding_key(Path::new("request"), Path::new("/../guide.md")),
        "/guide.md",
        "a parent component cannot escape an absolute filesystem root"
    );
    assert_eq!(
        crate::markdown_scope::finding_key(Path::new("request"), Path::new("/")),
        "/"
    );
}

#[test]
fn shortest_depths_use_a_single_multi_source_bfs_and_skip_duplicate_queue_entries() {
    let root = Path::new("/repo");
    let claude = root.join("CLAUDE.md");
    let second_root = root.join("SECOND.md");
    let shared = root.join("shared.md");
    let target = root.join("target.md");
    let graph = BTreeMap::from([
        (claude.clone(), vec![shared.clone(), shared.clone()]),
        (second_root.clone(), vec![target.clone()]),
        (shared, vec![target.clone()]),
        (target.clone(), Vec::new()),
    ]);
    assert_eq!(
        graph::shortest_depths(&[claude.clone(), second_root.clone()], &graph),
        BTreeMap::from([
            (claude, 0),
            (second_root, 0),
            (root.join("shared.md"), 1),
            (target, 1),
        ])
    );
}
#[test]
fn scoped_states_ignore_targets_without_a_matching_scope() {
    let root = fixture("paths");
    let targets = vec![root.join("lost.md")];
    let sources = crate::markdown_link_display_text::tests::FileSources;
    let mut plan = crate::markdown_facts::MarkdownFactPlan::default();
    plan.request_pulldown(targets.clone());
    let facts = crate::markdown_facts::MarkdownFactMap::prepare(&plan, &sources);
    let exclude_roots =
        no_mistakes_rule_kernel::path_filter::GlobMatcher::new(&[], "excludeRoots").unwrap();
    let (states, names) = scoped_states(
        &root,
        &[no_mistakes_invocation::RepoPath::resolve_os_path(
            &root, "docs",
        )],
        &targets,
        &targets,
        ScopeOptions {
            roots: &BTreeSet::from(["CLAUDE.md".to_string()]),
            indexes: &BTreeSet::from(["README.md".to_string()]),
            exclude_roots: &exclude_roots,
            max_depth: DEFAULT_MAX_DEPTH,
            facts: &facts,
        },
    )
    .unwrap();
    assert!(states.is_empty());
    assert!(names.is_empty());
}

// Output cases moved to cli_mrf_snapshot_markdown_reachability. Keep bounded
// index traversal that check JSON cannot distinguish.

#[test]
fn bounded_index_traversal_handles_cycles_duplicate_links_and_multiple_roots() {
    let path = |name: &str| PathBuf::from(name);
    let graph = BTreeMap::from([
        (
            path("AGENTS.md"),
            vec![path("README.md"), path("README.md")],
        ),
        (
            path("README.md"),
            vec![path("README.md"), path("domain/README.md")],
        ),
        (
            path("domain/README.md"),
            vec![path("README.md"), path("guide.md")],
        ),
        (path("other/AGENTS.md"), vec![path("direct.md")]),
        (path("guide.md"), vec![path("forbidden.md")]),
        (path("direct.md"), vec![]),
        (path("forbidden.md"), vec![]),
    ]);
    let seeds = [path("AGENTS.md"), path("other/AGENTS.md")];
    let indexes = BTreeSet::from(["README.md".to_string()]);
    let reachable = graph::index_reachable(&seeds, &indexes, &graph, 3);
    assert!(reachable.contains(Path::new("guide.md")));
    assert!(reachable.contains(Path::new("direct.md")));
    assert!(!reachable.contains(Path::new("forbidden.md")));
    assert!(!graph::index_reachable(&seeds, &indexes, &graph, 2).contains(Path::new("guide.md")));
    assert!(!graph::index_reachable(&[], &indexes, &graph, 3).contains(Path::new("guide.md")));
}
