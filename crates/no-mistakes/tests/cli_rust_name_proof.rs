//! A Rust name in another crate links when what the file writes proves it. Where
//! it can neither be linked nor ruled out, the graph says so and a test plan
//! follows it. Each case sits beside a twin that must stay quiet.
use crate::common::{fixture, run, stdout};
use std::path::Path;

fn report(root: &Path, args: &[&str]) -> serde_json::Value {
    let mut full = args.to_vec();
    full.extend(["--format", "json", "--root", root.to_str().unwrap()]);
    let output = run(&full);
    assert!(output.status.code().is_some_and(|code| code < 2));
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn strings(value: &serde_json::Value, key: &str) -> Vec<String> {
    let items = value.as_array().unwrap().iter();
    items
        .map(|item| item[key].as_str().unwrap().to_string())
        .collect()
}

/// The direct dependencies of a `kiosk` file, and the files the graph is unsure of.
fn kiosk(file: &str) -> (Vec<String>, Vec<String>) {
    let root = fixture("rust-name-proof");
    let source = format!("crates/kiosk/src/{file}");
    let found = report(&root, &["dependencies", &source, "--depth", "1"]);
    let unsure = found["diagnostics"].as_array().unwrap().iter();
    let unsure = unsure.map(|item| {
        assert_eq!(item["kind"], "unplaced-rust-name");
        item["candidates"][0].as_str().unwrap().to_string()
    });
    (strings(&found["files"], "path"), unsure.collect())
}

#[test]
fn an_impl_in_a_module_named_like_the_consumers_own_stays_linked() {
    let (files, unsure) = kiosk("run.rs");
    assert_eq!(
        files,
        [
            "crates/kiosk/src/config.rs",
            "crates/tally/src/config.rs",
            "crates/tally/src/ledger.rs",
        ]
    );
    assert!(unsure.is_empty());
    // The same imports, without the call.
    let (files, unsure) = kiosk("idle.rs");
    assert_eq!(
        files,
        ["crates/kiosk/src/config.rs", "crates/tally/src/ledger.rs"]
    );
    assert!(unsure.is_empty());
}

#[test]
fn a_method_on_a_type_that_is_not_written_is_reported_as_unknown() {
    let (files, unsure) = kiosk("factory.rs");
    assert!(!files.contains(&"crates/tally/src/config.rs".to_string()));
    assert_eq!(unsure, ["crates/tally/src/config.rs"]);
    // Through a re-export in a crate that is not analyzed.
    let (files, unsure) = kiosk("via.rs");
    assert_eq!(files, ["crates/kiosk/src/config.rs"]);
    assert_eq!(unsure, ["crates/tally/src/config.rs"]);
    // The same value, with no method called on it.
    assert!(kiosk("quiet.rs").1.is_empty());
}

#[test]
fn a_child_module_is_reached_for_its_own_types_only() {
    let (files, unsure) = kiosk("wire.rs");
    assert_eq!(
        files,
        [
            "crates/tally/src/net/mod.rs",
            "crates/tally/src/net/send.rs"
        ]
    );
    assert!(unsure.is_empty());
    // `Vec::new` must not reach `Pool::new`.
    let (files, unsure) = kiosk("listing.rs");
    assert_eq!(files, ["crates/tally/src/net/mod.rs"]);
    assert!(unsure.is_empty());
}

#[test]
fn a_files_own_type_does_not_reach_another_crate() {
    assert_eq!(kiosk("store.rs"), (Vec::new(), Vec::new()));
    // The same module name, written as a path into the other crate.
    assert_eq!(kiosk("checkout.rs").0, ["crates/tally/src/store.rs"]);
}

#[test]
fn test_impact_and_symbol_queries_follow_an_unknown_name() {
    let root = fixture("rust-name-proof");
    let file = "crates/tally/src/config.rs";
    let plan = report(&root, &["tests", "impact", file]);
    let tests = plan["selected_tests"].as_array().unwrap();
    let factory = tests
        .iter()
        .find(|test| test["test_file"] == "crates/kiosk/tests/factory.rs")
        .unwrap();
    // Without the guessed link, the only route is through the crate root.
    let path = factory["reasons"][0]["path"].to_string();
    assert!(path.contains("crates/kiosk/src/factory.rs"), "{path}");
    let used = report(&root, &["dead-exports", file]);
    assert_eq!(used["results"][0]["importerCount"], 3);
    let sites = report(&root, &["call-sites", file, "limit"]);
    assert_eq!(
        strings(&sites["callSites"], "file"),
        [
            "crates/kiosk/src/factory.rs",
            "crates/kiosk/src/run.rs",
            "crates/kiosk/src/via.rs",
        ]
    );
}
