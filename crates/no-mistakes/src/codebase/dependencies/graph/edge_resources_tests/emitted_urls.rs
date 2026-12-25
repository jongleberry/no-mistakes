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
