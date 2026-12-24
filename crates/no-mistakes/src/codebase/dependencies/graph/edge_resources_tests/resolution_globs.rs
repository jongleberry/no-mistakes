use super::*;
use crate::codebase::ts_resources::{
    ResourceCall, ResourceCallKind, ResourceDiagnosticKind, ResourcePath, ResourcePathBase,
};
use no_mistakes_invocation::RepoPath;

#[test]
fn resource_edges_cover_source_module_globs_invalid_patterns_and_missing_exact_paths() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture("resource-impact"));
    let consumer = RepoPath::resolve_os_path(&root, "consumer.ts");
    let page = RepoPath::resolve_os_path(&root, "resources/page.txt");
    let facts = TsFactMap::from([(
        consumer.clone(),
        TsFileFacts {
            resource_calls: vec![
                ResourceCall {
                    kind: ResourceCallKind::Glob,
                    path: ResourcePath {
                        value: "././resources/*.txt".to_string(),
                        base: ResourcePathBase::AnalysisRoot,
                    },
                    cwd: None,
                    line: 1,
                    function_scope: None,
                    function_scope_id: None,
                },
                ResourceCall {
                    kind: ResourceCallKind::GlobSync,
                    path: ResourcePath {
                        value: "resources/*.txt".to_string(),
                        base: ResourcePathBase::SourceModule,
                    },
                    cwd: None,
                    line: 2,
                    function_scope: None,
                    function_scope_id: None,
                },
                ResourceCall {
                    kind: ResourceCallKind::Glob,
                    path: ResourcePath {
                        value: "[".to_string(),
                        base: ResourcePathBase::AnalysisRoot,
                    },
                    cwd: None,
                    line: 3,
                    function_scope: None,
                    function_scope_id: None,
                },
                ResourceCall {
                    kind: ResourceCallKind::ReadFileSync,
                    path: ResourcePath {
                        value: "missing.txt".to_string(),
                        base: ResourcePathBase::AnalysisRoot,
                    },
                    cwd: None,
                    line: 4,
                    function_scope: None,
                    function_scope_id: None,
                },
            ],
            ..TsFileFacts::default()
        },
    )]);
    let (edges, _, diagnostics) = collect_resource_edges(
        &root,
        std::slice::from_ref(&consumer),
        &facts,
        &[consumer.clone(), page.clone()],
        &crate::codebase::analysis_session::PathInterner::new(),
    );
    assert_eq!(
        diagnostics,
        [ResourceGraphDiagnostic {
            consumer: consumer.clone(),
            kind: ResourceDiagnosticKind::UnsupportedPattern,
            line: 3,
            module_closure: false,
        }]
    );
    assert!(edges
        .iter()
        .any(|(_, target, _)| target.as_file() == Some(page.as_path())));

    let missing_root = PathBuf::from("/no-mistakes-missing-resource-root");
    let (edges, _, _) = collect_resource_edges(
        &missing_root,
        std::slice::from_ref(&consumer),
        &facts,
        std::slice::from_ref(&page),
        &crate::codebase::analysis_session::PathInterner::new(),
    );
    assert!(edges.is_empty());
}

// `a-b` and `a.ts` sort between `a` and `a/x`.
const CANDIDATES: [&str; 9] = [
    "/r/C:/x", "/r/a", "/r/a b/x", "/r/a-b/x", "/r/a.ts", "/r/a/x", "/r/a/y/x", "/r/b/x", "/s/a/x",
];

fn glob_key(cwd: &str, pattern: &str) -> ResourceResolutionKey {
    ResourceResolutionKey::Glob {
        cwd: cwd.into(),
        pattern: pattern.to_string(),
    }
}

#[test]
fn resource_keys_find_the_same_files_as_a_full_scan() {
    let candidates = CANDIDATES.map(PathBuf::from);
    let expand = |key: ResourceResolutionKey| -> Vec<_> {
        let paths = expand_resource_key(&key, &candidates).expect("a parsed glob");
        paths
            .into_iter()
            .map(|path| path.display().to_string())
            .collect()
    };
    let glob = |cwd: &str, pattern: &str| expand(glob_key(cwd, pattern));
    let directory = |path: &str| expand(ResourceResolutionKey::Directory(path.into()));
    assert_eq!(
        expand(ResourceResolutionKey::Exact("/r/a".into())),
        ["/r/a"]
    );
    assert!(expand(ResourceResolutionKey::Exact("/r/c".into())).is_empty());
    assert_eq!(directory("/r/a"), ["/r/a/x"]);
    assert_eq!(directory("/r"), ["/r/a", "/r/a.ts"]);
    assert_eq!(glob("/r", "a/**"), ["/r/a/x", "/r/a/y/x"]);
    assert_eq!(glob("/r", "a*/x"), ["/r/a/x", "/r/a b/x", "/r/a-b/x"]);
    assert_eq!(glob("/r", "{a,b}/x"), ["/r/a/x", "/r/b/x"]);
    assert_eq!(glob("/r", "a b/x"), ["/r/a b/x"]);
    assert_eq!(glob("/r", "C:/*"), ["/r/C:/x"]);
    assert_eq!(glob("/r/b", "/r/a/*"), ["/r/a/x"]);
    assert_eq!(glob("/r/b", "/*/a/x"), ["/r/a/x", "/s/a/x"]);
    // A pattern matches text, so it never climbs out of its directory.
    assert!(glob("/r/a", "../b/*").is_empty());

    let patterns = [
        "",
        "/",
        "/*/a/x",
        "/**/x",
        "/r/a/*",
        "/r/a",
        "/{r,s}/a/x",
        "//r/a/*",
        "./a/*",
        "./*",
        "../b/*",
        "../*",
        "*",
        "*/x",
        "**/x",
        "?/x",
        "[ab]/x",
        "{a,b}/x",
        "{a/y,b}/x",
        "C:/*",
        "C:/r/a/*",
        "C:/**/x",
        "C:",
        "\\a/x",
        "\\*/x",
        "a b/x",
        "a b/*",
        "a/x",
        "a/*",
        "a//x",
        "a/../b/x",
        "a",
        "é/x",
    ];
    for cwd in ["/", "/r", "/r/a", "/r/b", "/s", "C:/r"] {
        for pattern in patterns {
            let key = glob_key(cwd, pattern);
            assert_eq!(
                expand_resource_key(&key, &candidates),
                matching_targets(&key, &candidates),
                "{pattern:?} in {cwd}"
            );
        }
    }
}

#[test]
fn a_module_url_key_finds_the_file_and_the_sources_that_emit_it() {
    let candidates = [
        "/r/a.cjs",
        "/r/a.cts",
        "/r/a.js",
        "/r/a.js.map",
        "/r/a.json",
        "/r/a.mts",
        "/r/a.ts",
        "/r/a.wasm",
        "/r/b.tsx",
        "/r/c.js",
    ]
    .map(PathBuf::from);
    for (url, expected) in [
        ("/r/a.js", &["/r/a.js", "/r/a.ts"][..]),
        ("/r/a.cjs", &["/r/a.cjs", "/r/a.cts"]),
        ("/r/a.mjs", &["/r/a.mts"]),
        ("/r/a.ts", &["/r/a.ts"]),
        ("/r/a.wasm", &["/r/a.wasm"]),
        ("/r/b.js", &["/r/b.tsx"]),
        ("/r/c.js", &["/r/c.js"]),
        ("/r/d.js", &[]),
    ] {
        let key = ResourceResolutionKey::Emitted(url.into());
        let expected: Vec<_> = expected.iter().map(PathBuf::from).collect();
        assert_eq!(
            expand_resource_key(&key, &candidates),
            Some(expected),
            "{url}"
        );
        assert_eq!(
            expand_resource_key(&key, &candidates),
            matching_targets(&key, &candidates),
            "{url}"
        );
    }
}

#[test]
fn resource_keys_look_only_at_the_directories_they_spell_out() {
    let candidates = CANDIDATES.map(PathBuf::from);
    let scanned = |key: ResourceResolutionKey| key_candidates(&key, &candidates).len();
    assert_eq!(scanned(ResourceResolutionKey::Exact("/r/a".into())), 1);
    assert_eq!(scanned(ResourceResolutionKey::Exact("/r/c".into())), 0);
    assert_eq!(scanned(ResourceResolutionKey::Directory("/r/b".into())), 1);
    assert_eq!(scanned(glob_key("/r", "b/**")), 1);
    assert_eq!(scanned(glob_key("/r/b", "/s/*/x")), 1);
    assert_eq!(scanned(glob_key("/r", "C:/*")), 1);
    assert_eq!(scanned(glob_key("/r/b", "/**/x")), CANDIDATES.len());
    // A drive is absolute only on Windows, so check the text it searches from.
    for (pattern, directory) in [
        ("C:/r/a/*.json", "C:/r/a/"),
        ("C:/**/*.json", "C:/"),
        ("/**/*.json", "/"),
        ("**/*.json", ""),
    ] {
        assert_eq!(literal_directory(pattern), directory, "{pattern}");
    }
}
