use super::{
    checked_root_relative_spellings, checked_spellings, with_root_relative_spellings, RootKind,
};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/shop");
    crate::codebase::ts_resolver::normalize_path(&root)
}

fn fixture_root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queues-server-missing-paths/fixture");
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

#[test]
fn checked_root_relative_spellings_validates_files() {
    let root = fixture_root();
    assert_eq!(
        checked_root_relative_spellings(&root, &[]).unwrap(),
        Vec::<String>::new()
    );
    let existing = ["./src/unrelated.ts".to_string()];
    assert_eq!(
        checked_root_relative_spellings(&root, &existing).unwrap(),
        ["./src/unrelated.ts", "src/unrelated.ts"]
    );
    let missing = ["src/missing.ts".to_string()];
    assert_eq!(
        checked_root_relative_spellings(&root, &missing)
            .unwrap_err()
            .to_string(),
        "not a file: src/missing.ts"
    );
}

#[test]
fn checked_spellings_supports_known_nodes_fragments_and_routes() {
    let root = fixture_root();
    let known = ["default#orders", "src/queues.ts#sendDigest", "/app/orders"];
    let is_known = |name: &str| known.contains(&name);

    assert_eq!(
        checked_spellings(
            &root,
            &[
                "default#orders".into(),
                "./src/queues.ts#sendDigest".into(),
                "src/queues.ts#other".into(),
            ],
            RootKind::Queue,
            is_known,
        )
        .unwrap(),
        [
            "default#orders",
            "./src/queues.ts#sendDigest",
            "src/queues.ts#other",
            "src/queues.ts#sendDigest",
        ]
    );
    assert_eq!(
        checked_spellings(
            &root,
            &["src/missing.ts#sendDigest".into()],
            RootKind::Queue,
            is_known,
        )
        .unwrap_err()
        .to_string(),
        "not a file: src/missing.ts"
    );

    assert_eq!(
        checked_spellings(
            &root,
            &["/api/nonexistent".into(), "/app/orders".into()],
            RootKind::Server,
            is_known,
        )
        .unwrap(),
        ["/api/nonexistent", "/app/orders"]
    );
    let abs_missing = root.join("src/missing.ts").to_string_lossy().into_owned();
    assert_eq!(
        checked_spellings(
            &root,
            std::slice::from_ref(&abs_missing),
            RootKind::Server,
            is_known
        )
        .unwrap_err()
        .to_string(),
        format!("not a file: {abs_missing}")
    );
}

#[test]
fn checked_server_route_can_share_the_root_prefix_without_an_edge() {
    let names = ["/app/orders".to_owned()];
    let checked = checked_spellings(Path::new("/app"), &names, RootKind::Server, |_| false);
    assert_eq!(checked.unwrap()[0], names[0]);
}
