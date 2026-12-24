use super::with_root_relative_spellings;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/shop");
    crate::codebase::ts_resolver::normalize_path(&root)
}

fn added(argument: &str) -> Option<String> {
    let given = [argument.to_string()];
    let mut spellings = with_root_relative_spellings(&root(), &given);
    assert_eq!(spellings.remove(0), argument);
    assert!(spellings.len() <= 1, "{spellings:?}");
    spellings.pop()
}

#[test]
fn a_path_under_the_root_gains_its_root_relative_spelling() {
    let absolute = |file: &str| root().join(file).to_string_lossy().into_owned();
    for (argument, expected) in [
        ("./api/queue.ts".to_string(), "api/queue.ts"),
        ("../shop/api/queue.ts".to_string(), "api/queue.ts"),
        ("./api/queue.ts#welcome".to_string(), "api/queue.ts#welcome"),
        ("./web/**/*.tsx".to_string(), "web/**/*.tsx"),
        (absolute("api/queue.ts"), "api/queue.ts"),
        (absolute("api/queue.ts#welcome"), "api/queue.ts#welcome"),
        (absolute("web/**/*.tsx"), "web/**/*.tsx"),
        (absolute(""), ""),
    ] {
        assert_eq!(added(&argument).as_deref(), Some(expected), "{argument}");
    }
}

#[test]
fn other_arguments_stay_as_given() {
    for argument in [
        "api/queue.ts",
        "api/queue.ts#welcome",
        "web/**/*.tsx",
        "/api/orders",
        "../other/api/queue.ts",
        "",
    ] {
        assert_eq!(added(argument), None, "{argument}");
    }
}

#[test]
fn an_unnormalized_root_gives_the_same_spelling() {
    let root = root().join("../shop/.");
    let given = ["./api/queue.ts".to_string()];
    assert_eq!(
        with_root_relative_spellings(&root, &given),
        ["./api/queue.ts", "api/queue.ts"]
    );
}
