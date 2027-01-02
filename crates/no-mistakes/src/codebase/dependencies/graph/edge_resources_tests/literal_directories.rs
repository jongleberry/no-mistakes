use super::*;
use no_mistakes_invocation::RepoPath;

const FOLDERS: [&str; 8] = [
    "plain",
    "[slug]",
    "[user-id]",
    "[...rest]",
    "[[...rest]]",
    "(group)",
    "{a}",
    "{a,b}",
];

fn repository(prefix: &str) -> tempfile::TempDir {
    let source = RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/resource-glob-literal-directories",
    );
    let destination = tempfile::Builder::new().prefix(prefix).tempdir().unwrap();
    crate::test_support::materialize_saved_fixture_into(&source, destination)
}

fn importers(graph: &DepGraph, root: &Path, file: &str) -> Vec<String> {
    let mut found: Vec<_> = graph
        .dependents_of(
            &[NodeId::file(RepoPath::resolve_os_path(root, file))],
            None,
            None,
        )
        .iter()
        .filter(|entry| entry.via.contains(&EdgeKind::Resource))
        .filter_map(|entry| entry.node.as_file())
        .map(|path| crate::codebase::ts_source::relative_slash_path(root, path))
        .collect();
    found.sort();
    found
}

/// The checkout folder is a path too, so it gets the same names.
#[test]
fn folder_names_are_never_glob_syntax() {
    for prefix in ["plain", "[repo]", "{x,y}"] {
        let repository = repository(prefix);
        let root = crate::codebase::ts_resolver::normalize_path(repository.path());
        let tsconfig = crate::codebase::ts_resolver::load_tsconfig(&RepoPath::resolve_os_path(
            &root,
            "tsconfig.json",
        ))
        .unwrap();
        let graph = DepGraph::build(&root, &tsconfig).unwrap();
        for folder in FOLDERS {
            let mut expected = vec![
                format!("app/{folder}/cwd.ts"),
                format!("app/{folder}/page.ts"),
            ];
            if folder == "[user-id]" {
                expected.insert(0, "app/[slug]/literal-cwd.ts".to_string());
            }
            let markdown = format!("app/{folder}/posts/a.md");
            assert_eq!(importers(&graph, &root, &markdown), expected, "{prefix}");
            let text = format!("app/{folder}/posts/a.txt");
            assert!(
                importers(&graph, &root, &text).is_empty(),
                "{prefix}: {text}"
            );
        }
        for twin in ["s", "r", "r]", "group", "a", "b"] {
            let markdown = format!("app/{twin}/posts/a.md");
            assert!(
                importers(&graph, &root, &markdown).is_empty(),
                "{prefix}: {markdown}"
            );
        }
        // What the author wrote is still a glob.
        for file in ["a", "b", "c", "d"].map(|name| format!("app/[slug]/authored/{name}.md")) {
            assert_eq!(
                importers(&graph, &root, &file),
                ["app/[slug]/authored.ts"],
                "{prefix}"
            );
        }
        for name in ["e", "[ab]"] {
            let file = format!("app/[slug]/authored/{name}.md");
            assert!(
                importers(&graph, &root, &file).is_empty(),
                "{prefix}: {file}"
            );
        }
        let unparsed: Vec<_> = graph
            .resource_diagnostics()
            .iter()
            .map(|found| crate::codebase::ts_source::relative_slash_path(&root, &found.consumer))
            .collect();
        assert_eq!(unparsed, ["app/[slug]/unparsed.ts"], "{prefix}");
        assert_eq!(
            importers(&graph, &root, "shared/readme.md"),
            ["app/[slug]/authored.ts"],
            "{prefix}"
        );
    }
}

fn module_key(consumer: &str, pattern: &str) -> ResourceResolutionKey {
    let call = crate::codebase::ts_resources::ResourceCall {
        url_start: None,
        kind: crate::codebase::ts_resources::ResourceCallKind::GlobSync,
        path: crate::codebase::ts_resources::ResourcePath {
            value: pattern.to_string(),
            base: crate::codebase::ts_resources::ResourcePathBase::SourceModule,
        },
        cwd: None,
        line: 1,
        function_scope: None,
        function_scope_id: None,
    };
    resource_resolution_key(Path::new("/r"), Path::new(consumer), &call, &|_, _| {
        Vec::new()
    })
}

/// Windows cannot check out `*` or `?`, so these names have no saved fixture.
#[test]
fn wildcard_folder_names_match_only_themselves() {
    let candidates = ["/r/a*?/x.md", "/r/a/x.md", "/r/abc/x.md"].map(PathBuf::from);
    let targets = matching_targets(&module_key("/r/a*?/page.ts", "./*.md"), &candidates).unwrap();
    assert_eq!(targets, [PathBuf::from("/r/a*?/x.md")]);
}

#[test]
fn a_module_pattern_above_the_filesystem_root_matches_nothing() {
    let candidates = ["/r/x.md", "/x.md"].map(PathBuf::from);
    let targets =
        matching_targets(&module_key("/r/page.ts", "../../../*.md"), &candidates).unwrap();
    assert!(targets.is_empty());
    let targets = matching_targets(&module_key("/r/[a]/page.ts", "/r/*.md"), &candidates).unwrap();
    assert_eq!(targets, [PathBuf::from("/r/x.md")]);
}

#[test]
fn a_bracket_folder_narrows_a_large_inventory() {
    let mut candidates: Vec<_> = (0..20_000)
        .map(|index| PathBuf::from(format!("/r/packages/p{index}/readme.md")))
        .chain(
            ["a.md", "b.md", "c.txt"]
                .map(|name| PathBuf::from(format!("/r/app/[slug]/posts/{name}"))),
        )
        .collect();
    crate::codebase::ts_source::sort_os_str_paths(&mut candidates);
    let key = module_key("/r/app/[slug]/page.ts", "./posts/*.md");
    assert_eq!(key_candidates(&key, &candidates).len(), 3);
    assert_eq!(matching_targets(&key, &candidates).unwrap().len(), 2);
}
