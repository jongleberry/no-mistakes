use super::*;

fn cache(uses: &str, path: &str, key_pattern: &str) -> CacheKeyShape {
    CacheKeyShape {
        uses: uses.to_owned(),
        path: path.to_owned(),
        key_pattern: key_pattern.to_owned(),
    }
}

fn setup(uses: &str, max_minutes: u64) -> SetupDeadline {
    SetupDeadline {
        uses: uses.to_owned(),
        max_minutes,
    }
}

#[test]
fn rejects_empty_and_malformed_options() {
    let empty = compile(Options::default()).unwrap_err().to_string();
    assert!(empty.contains("caches/setup"), "{empty}");

    let bad_include = compile(Options {
        include: vec!["[".into()],
        setup: vec![setup("actions/setup-node", 5)],
        ..Options::default()
    })
    .unwrap_err()
    .to_string();
    assert!(bad_include.contains("include[0]"), "{bad_include}");

    let blank_include = compile(Options {
        include: vec!["   ".into()],
        setup: vec![setup("actions/setup-node", 5)],
        ..Options::default()
    })
    .unwrap_err()
    .to_string();
    assert!(blank_include.contains("include[0]"), "{blank_include}");

    let bad_path = compile(Options {
        caches: vec![cache("actions/cache", "./", "v1")],
        ..Options::default()
    })
    .unwrap_err()
    .to_string();
    assert!(bad_path.contains("caches[0].path"), "{bad_path}");

    let expr_path = compile(Options {
        caches: vec![cache("actions/cache", "${{ env.CACHE }}", "v1")],
        ..Options::default()
    })
    .unwrap_err()
    .to_string();
    assert!(expr_path.contains("caches[0].path"), "{expr_path}");

    let dup_path = compile(Options {
        caches: vec![
            cache("actions/cache", ".cache/a/", "v1"),
            cache("actions/cache", "./.cache/a", "v2"),
        ],
        ..Options::default()
    })
    .unwrap_err()
    .to_string();
    assert!(dup_path.contains("caches[1].path"), "{dup_path}");

    let empty_pattern = compile(Options {
        caches: vec![cache("actions/cache", ".cache/a", "  ")],
        ..Options::default()
    })
    .unwrap_err()
    .to_string();
    assert!(
        empty_pattern.contains("caches[0].keyPattern"),
        "{empty_pattern}"
    );

    let bad_pattern = compile(Options {
        caches: vec![cache("actions/cache", ".cache/a", "(")],
        ..Options::default()
    })
    .unwrap_err()
    .to_string();
    assert!(
        bad_pattern.contains("caches[0].keyPattern"),
        "{bad_pattern}"
    );
}

#[test]
fn validates_families_deadlines_and_defaults() {
    let with_ref = compile(Options {
        setup: vec![setup("actions/setup-node@v4", 5)],
        ..Options::default()
    })
    .unwrap_err()
    .to_string();
    assert!(with_ref.contains("setup[0].uses"), "{with_ref}");

    let with_ws = compile(Options {
        setup: vec![setup("actions/setup node", 5)],
        ..Options::default()
    })
    .unwrap_err()
    .to_string();
    assert!(with_ws.contains("setup[0].uses"), "{with_ws}");

    let bad_family = compile(Options {
        setup: vec![setup("${{ inputs.action }}", 5)],
        ..Options::default()
    })
    .unwrap_err()
    .to_string();
    assert!(bad_family.contains("setup[0].uses"), "{bad_family}");

    let zero_cap = compile(Options {
        setup: vec![setup("actions/setup-node", 0)],
        ..Options::default()
    })
    .unwrap_err()
    .to_string();
    assert!(zero_cap.contains("setup[0].maxMinutes"), "{zero_cap}");

    let over_cap = compile(Options {
        setup: vec![setup("actions/setup-node", 361)],
        ..Options::default()
    })
    .unwrap_err()
    .to_string();
    assert!(over_cap.contains("setup[0].maxMinutes"), "{over_cap}");

    let dup_setup = compile(Options {
        setup: vec![
            setup("actions/setup-node", 5),
            setup("actions/setup-node", 10),
        ],
        ..Options::default()
    })
    .unwrap_err()
    .to_string();
    assert!(dup_setup.contains("setup[1].uses"), "{dup_setup}");

    let compiled = compile(Options {
        caches: vec![cache("actions/cache", "./.cache/foo/", "prefix-.*")],
        setup: vec![setup("actions/setup-node", 10)],
        ..Options::default()
    })
    .unwrap();
    assert_eq!(compiled.include.len(), 4);
    assert!(compiled.caches["actions/cache"].contains_key(".cache/foo"));
    assert_eq!(compiled.setup.get("actions/setup-node"), Some(&10));
}
