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
    // New root sources must join a suite; duplicates and missing files fail too.
    assert_eq!(registrations, root_sources(&tests));
}

#[test]
fn every_sibling_crate_suite_registers_each_integration_source_once() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut checked = Vec::new();
    for entry in std::fs::read_dir(&crates).unwrap() {
        let crate_root = entry.unwrap().path();
        let Ok(text) = std::fs::read_to_string(crate_root.join("Cargo.toml")) else {
            continue;
        };
        let manifest: toml::Value = toml::from_str(&text).unwrap();
        if manifest["package"]
            .get("autotests")
            .and_then(toml::Value::as_bool)
            != Some(false)
        {
            continue;
        }
        let name = manifest["package"]["name"].as_str().unwrap().to_string();
        // `no-mistakes` has its own stricter check above.
        if name == "no-mistakes" {
            continue;
        }
        let tests = crate_root.join("tests");
        let sources: Vec<_> = manifest["test"]
            .as_array()
            .unwrap()
            .iter()
            .map(|target| {
                assert!(target.get("required-features").is_none(), "{name}");
                (crate_root.join(target["path"].as_str().unwrap()), true)
            })
            .collect();
        let registrations = integration_registration::collect(&tests, &sources).unwrap();
        assert_eq!(
            registrations,
            root_sources(&tests),
            "{name}: every tests/*.rs file must be declared once, as a [[test]] target or a \
             `#[path]` module of one (tests/suite/mod.rs)"
        );
        checked.push(name);
    }
    // Guard the guard: these crates link their integration tests as one suite.
    for suite in ["no-mistakes-dynamodb-engine", "no-mistakes-postgres-rules"] {
        assert!(checked.iter().any(|name| name == suite), "{checked:?}");
    }
}

/// The files Cargo would auto-discover in `tests`, each expected once.
fn root_sources(tests: &Path) -> BTreeMap<String, usize> {
    std::fs::read_dir(tests)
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
                path.strip_prefix(tests)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace('\\', "/"),
                1,
            )
        })
        .collect()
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
        "files under crates/no-mistakes-cli/tests starting with `suite_` must be declared as [[test]] targets in Cargo.toml: {undeclared:?}"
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
