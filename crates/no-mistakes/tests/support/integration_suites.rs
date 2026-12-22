//! Keep explicit Cargo test registration complete as integration modules are added.
use std::collections::BTreeMap;
use std::path::Path;

#[path = "integration_registration.rs"]
mod integration_registration;
#[path = "integration_registration_tests.rs"]
mod integration_registration_tests;
#[path = "integration_scope_tests.rs"]
mod integration_scope_tests;

#[test]
fn every_integration_source_is_registered_once() {
    let crate_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let tests = crate_root.join("tests");
    let manifest: toml::Value =
        toml::from_str(&std::fs::read_to_string(crate_root.join("Cargo.toml")).unwrap()).unwrap();
    assert_eq!(manifest["package"]["autotests"].as_bool(), Some(false));
    let mut sources = Vec::new();
    for target in manifest["test"].as_array().unwrap() {
        // Feature-gating a suite would silently drop formerly unconditional tests.
        assert!(target.get("required-features").is_none());
        let source = crate_root.join(target["path"].as_str().unwrap());
        assert_eq!(source.parent(), Some(tests.as_path()));
        sources.push((
            source,
            target["name"].as_str().unwrap().starts_with("suite_"),
        ));
    }
    let registrations = integration_registration::collect(&tests, &sources).unwrap();
    let expected: BTreeMap<_, _> = std::fs::read_dir(&tests)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter_map(|path| {
            if path.extension().is_some_and(|extension| extension == "rs") {
                Some(path)
            } else if path.is_dir() && path.join("main.rs").is_file() {
                // Cargo also auto-discovered tests/<name>/main.rs before consolidation.
                Some(path.join("main.rs"))
            } else {
                None
            }
        })
        .map(|path| {
            (
                path.strip_prefix(&tests)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace('\\', "/"),
                1,
            )
        })
        .collect();
    // New root sources must join a suite; duplicates and missing files fail too.
    assert_eq!(registrations, expected);
}

#[test]
fn only_declared_cargo_test_targets_start_with_suite_prefix() {
    let crate_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let tests = crate_root.join("tests");
    let manifest: toml::Value =
        toml::from_str(&std::fs::read_to_string(crate_root.join("Cargo.toml")).unwrap()).unwrap();
    let declared: Vec<_> = manifest["test"]
        .as_array()
        .unwrap()
        .iter()
        .map(|target| crate_root.join(target["path"].as_str().unwrap()))
        .collect();
    let undeclared = integration_registration::undeclared_suite_files(&tests, &declared).unwrap();
    assert!(
        undeclared.is_empty(),
        "files under crates/no-mistakes/tests starting with `suite_` must be declared as [[test]] targets in Cargo.toml: {undeclared:?}"
    );
}

fn routes(root: &Path, paths: &[&str]) -> serde_json::Value {
    plan(root, paths, &["--generic-only"])
}

fn plan(root: &Path, paths: &[&str], flags: &[&str]) -> serde_json::Value {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .arg("impacted-checks")
        .args(paths)
        .arg("--root")
        .arg(root)
        .args(["--format", "json"])
        .args(flags)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}
