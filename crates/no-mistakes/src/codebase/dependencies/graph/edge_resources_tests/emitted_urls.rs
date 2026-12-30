use super::*;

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
        let key = ResourceResolutionKey::Emitted(vec![url.into()]);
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
fn a_module_url_key_stops_at_the_first_place_that_has_a_file() {
    let candidates = [
        "/r/beside/a.json",
        "/r/src/a.js",
        "/r/src/a.json",
        "/r/src/a.ts",
        "/r/types/a.ts",
    ]
    .map(PathBuf::from);
    let places = ["/r/beside/a.js", "/r/src/a.js", "/r/types/a.js"].map(PathBuf::from);
    let key = ResourceResolutionKey::Emitted(places.into());
    let expected = Some(["/r/src/a.js", "/r/src/a.ts"].map(PathBuf::from).into());
    assert_eq!(expand_resource_key(&key, &candidates), expected);
    assert_eq!(matching_targets(&key, &candidates), expected);
}

#[test]
fn linked_resource_expansion_covers_directory_first_existing_emitted_and_html_bundle() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixture = std::fs::canonicalize(
        manifest_dir
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("test-cases")
            .join("tests-plan-from-git-diff")
            .join("linked-target")
            .join("glob-and-resources"),
    )
    .unwrap();
    let src = fixture.join("src");
    let alias = fixture.join("alias");
    let mut link_map = crate::fx::fx_map();
    link_map.insert(alias.clone(), src.clone());
    let mut directory_links = crate::fx::fx_set();
    directory_links.insert(alias.clone());
    let links = LinkedInputs {
        root: fixture,
        links: link_map,
        directory_links,
        skip: Vec::new(),
    };
    let mut candidates = vec![
        src.join("data.json"),
        src.join("index.html"),
        src.join("price.ts"),
        src.join("skip.ts"),
    ];
    candidates.sort();
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();

    assert_eq!(
        links.expand_resource(
            &ResourceResolutionKey::Directory(alias.clone()),
            &candidates,
            &session,
        ),
        Some([vec![alias.clone()], candidates.clone()].concat()).into()
    );
    assert_eq!(
        links.expand_resource(
            &ResourceResolutionKey::FirstExisting(vec![
                alias.join("missing.json"),
                alias.join("data.json"),
            ]),
            &candidates,
            &session,
        ),
        Some(vec![alias.clone(), src.join("data.json")]).into()
    );
    assert_eq!(
        links.expand_resource(
            &ResourceResolutionKey::Emitted(vec![alias.join("missing.js"), alias.join("price.js")]),
            &candidates,
            &session,
        ),
        Some(vec![alias.clone(), src.join("price.ts")]).into()
    );
    assert_eq!(
        links.expand_resource(
            &ResourceResolutionKey::HtmlBundle(alias.join("index.html")),
            &candidates,
            &session,
        ),
        Some(vec![alias.clone(), src.join("price.ts")]).into()
    );
    assert_eq!(
        links.expand_resource(
            &ResourceResolutionKey::HtmlBundle(alias.join("missing.html")),
            &candidates,
            &session,
        ),
        ResourceExpansion {
            targets: vec![alias],
            unresolved: true
        }
    );
}
