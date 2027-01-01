use super::PathSelector;
use std::path::Path;

fn matches(root: &str, raw: &str, path: &str) -> bool {
    let root = Path::new(root);
    PathSelector::new(root, raw)
        .unwrap()
        .matches(root, Path::new(path))
}

#[test]
fn folders_above_a_pattern_are_literal() {
    let root = "/no-mistakes-missing/[repo]/app";
    assert!(matches(
        root,
        "src/*.ts",
        "/no-mistakes-missing/[repo]/app/src/a.ts"
    ));
    assert!(!matches(
        root,
        "src/*.ts",
        "/no-mistakes-missing/r/app/src/a.ts"
    ));
    assert!(matches(
        root,
        "../lib/*.ts",
        "/no-mistakes-missing/[repo]/lib/a.ts"
    ));
    assert!(!matches(
        root,
        "../lib/*.ts",
        "/no-mistakes-missing/r/lib/a.ts"
    ));
    assert!(!matches(
        root,
        "../lib/*.ts",
        "/no-mistakes-missing/[repo]/app/lib/a.ts"
    ));
}

#[test]
fn an_authored_absolute_pattern_stays_a_glob() {
    let root = "/no-mistakes-missing/app";
    let raw = "/no-mistakes-missing/[ab]/*.ts";
    assert!(matches(root, raw, "/no-mistakes-missing/a/x.ts"));
    assert!(!matches(root, raw, "/no-mistakes-missing/c/x.ts"));
}
