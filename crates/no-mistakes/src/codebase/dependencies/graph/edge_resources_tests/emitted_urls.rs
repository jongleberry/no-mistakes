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
