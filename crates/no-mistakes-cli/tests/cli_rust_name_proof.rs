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
    // A turbofish call inside a macro is a call, and an indexed field is not.
    assert_eq!(kiosk("counted.rs").1, ["crates/tally/src/config.rs"]);
    assert!(kiosk("indexed.rs").1.is_empty());
}

#[test]
fn an_unknown_name_is_reported_under_the_rust_relationship_filter() {
    let root = fixture("rust-name-proof");
    let source = "crates/kiosk/src/factory.rs";
    let target = "crates/tally/src/config.rs";
    for (command, asked, other) in [
        ("dependencies", source, target),
        ("dependents", target, source),
    ] {
        let found = report(&root, &[command, asked, "--relationship", "rust"]);
        assert!(!strings(&found["files"], "path").contains(&other.to_string()));
        let noted = found["diagnostics"].as_array().unwrap().iter().any(|item| {
            item["kind"] == "unplaced-rust-name"
                && item["file"] == source
                && item["candidates"][0] == target
        });
        assert!(noted, "{command}: {found}");
        // A filter without `rust-use` has no edge that a name stands in for.
        let filtered = report(&root, &[command, asked, "--relationship", "import"]);
        let filtered = filtered["diagnostics"].to_string();
        assert!(!filtered.contains("unplaced-rust-name"), "{filtered}");
    }
}

#[test]
fn a_filter_that_drops_the_file_with_the_unknown_name_keeps_the_note() {
    let root = fixture("rust-name-proof");
    let test = "crates/kiosk/tests/factory.rs";
    let source = "crates/kiosk/src/factory.rs";
    let target = "crates/tally/src/config.rs";
    for filter in [["--filter", target], ["--test", "cargo"]] {
        let found = report(&root, &["dependencies", test, filter[0], filter[1]]);
        assert!(!strings(&found["files"], "path").contains(&source.to_string()));
        let noted = found["diagnostics"].as_array().unwrap().iter().any(|item| {
            item["kind"] == "unplaced-rust-name"
                && item["file"] == source
                && item["candidates"][0] == target
        });
        assert!(noted, "{filter:?}: {found}");
    }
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
fn a_method_call_does_not_reach_what_no_method_call_can() {
    let (files, unsure) = kiosk("report.rs");
    assert_eq!(files, ["crates/kiosk/src/config.rs"]);
    assert!(unsure.is_empty());
}

#[test]
fn a_path_into_a_dependency_that_leads_nowhere_is_reported() {
    // Inside `println!`.
    assert_eq!(kiosk("show.rs").1, ["crates/tally/src/config.rs"]);
    // A renamed re-export of the dependency is followed to the `impl`.
    let config = "crates/tally/src/config.rs".to_string();
    assert!(kiosk("shelf.rs").0.contains(&config));
    // The same name on a path that stays in this crate.
    assert!(kiosk("local.rs").1.is_empty());
    let root = fixture("rust-name-proof");
    let file = "crates/tally/src/config.rs";
    let used = report(&root, &["dead-exports", file]);
    let results = used["results"].as_array().unwrap();
    let cap = results.iter().find(|item| item["name"] == "cap").unwrap();
    assert_eq!(cap["referenced"], true);
    let sum = results.iter().find(|item| item["name"] == "sum").unwrap();
    assert_eq!(sum["referenced"], false);
}

#[test]
fn a_name_through_a_crate_that_is_not_listed_is_reported_and_keeps_its_test() {
    // An imported function, an imported type and a full path.
    for file in ["fetch.rs", "typed.rs", "full.rs"] {
        assert_eq!(kiosk(file).1, ["crates/tally/src/config.rs"], "{file}");
    }
    // Re-exported by a module of this crate, and the same from one that
    // declares the name itself.
    assert_eq!(kiosk("relayed.rs").1, ["crates/tally/src/config.rs"]);
    assert!(kiosk("holding.rs").1.is_empty());
    let (files, unsure) = kiosk("relayed_type.rs");
    assert!(!files.contains(&"crates/tally/src/config.rs".to_string()));
    assert_eq!(unsure, ["crates/tally/src/config.rs"]);
    assert!(kiosk("holding_type.rs").1.is_empty());
    let root = fixture("rust-name-proof");
    let file = "crates/tally/src/config.rs";
    let plan = report(&root, &["tests", "impact", file]);
    let tests = plan["selected_tests"].as_array().unwrap();
    let fetch = "crates/kiosk/tests/fetch.rs";
    assert!(
        tests.iter().any(|test| test["test_file"] == fetch),
        "{plan}"
    );
}

#[test]
fn an_impl_is_linked_only_where_the_member_is_written_on_its_type() {
    let ledger = "crates/tally/src/ledger.rs";
    // `Vec::new` beside a `&Ledger`.
    assert_eq!(kiosk("list.rs"), (vec![ledger.to_string()], Vec::new()));
    let config = "crates/tally/src/config.rs";
    for file in ["open.rs", "alias.rs", "inner.rs"] {
        assert_eq!(kiosk(file).0, [config, ledger], "{file}");
    }
    // Renamed by a `use … as` in a file that is imported.
    let shim = "crates/kiosk/src/shim.rs";
    let local = "crates/kiosk/src/config.rs";
    assert_eq!(kiosk("booked.rs").0, [local, shim, config, ledger]);
    // The type written as `<Ledger>`, as a `type` alias and as `Self`.
    for file in ["qualified.rs", "renamed.rs", "own.rs"] {
        assert_eq!(kiosk(file).0, [config, ledger], "{file}");
    }
    // `Self` is `Vec<u8>` here, so `Self::new` is not `Ledger::new`.
    assert_eq!(kiosk("other.rs").0, [ledger]);
    // `paths.rs` has an `Options` of its own, which `pick.rs` does not import.
    let paths = "crates/tally/src/paths.rs".to_string();
    let picked = kiosk("pick.rs").0;
    assert!(!picked.contains(&paths));
    assert!(picked.contains(&"crates/tally/src/rules.rs".to_string()));
    assert_eq!(kiosk("take.rs").0, [paths]);
}

fn forbidden(config: &str) -> serde_json::Value {
    let root = fixture("rust-name-proof");
    let config = root.join(config);
    report(&root, &["check", "--config", config.to_str().unwrap()])
}

#[test]
fn a_rule_reports_an_unknown_link_as_unanalyzable() {
    let found = forbidden("forbidden.yml");
    let rules = found["rules"].as_array().unwrap();
    let by_target = |target: &str| {
        let matches = rules.iter().filter(|item| item["target"] == target);
        matches.map(|item| item["file"].clone()).collect::<Vec<_>>()
    };
    assert_eq!(by_target("unanalyzable"), ["crates/kiosk/src/factory.rs"]);
    // The written type makes this one an ordinary finding.
    assert_eq!(
        by_target("crates/tally/src/config.rs"),
        ["crates/kiosk/src/run.rs"]
    );
    assert_eq!(rules.len(), 2, "{found}");
    insta::assert_snapshot!("unknown_link_findings", pretty(&found["rules"]));

    let advised = forbidden("forbidden-advise.yml");
    assert!(advised["rules"].as_array().unwrap().is_empty(), "{advised}");
    assert!(advised["advisories"]
        .to_string()
        .contains("cannot verify whether"));

    // The rule's own `message` does not hide the file and the name.
    let worded = forbidden("forbidden-message.yml");
    let message = worded["rules"][0]["message"].as_str().unwrap();
    assert!(
        message.contains("`limit` in crates/kiosk/src/factory.rs"),
        "{worded}"
    );

    let excepted = forbidden("forbidden-allowed.yml");
    assert!(
        excepted["rules"].as_array().unwrap().is_empty(),
        "{excepted}"
    );
    assert!(!excepted["advisories"].to_string().contains("allow"));
}

fn pretty(value: &serde_json::Value) -> String {
    serde_json::to_string_pretty(value).unwrap()
}

#[test]
fn a_rule_follows_one_unknown_name_to_the_next() {
    // `open.rs` may call `tally`'s `limit`, which may call `vault`'s `seal`.
    let found = report(&fixture("rust-name-chain"), &["check"]);
    insta::assert_snapshot!("chained_unknown_names", pretty(&found["rules"]));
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
    // The warning names both files from the root, not by this machine's path.
    let test_plan = report(&root, &["tests", "plan", "vitest", "--changed-file", file]);
    let root_text = root.to_str().unwrap();
    let warnings = test_plan["warnings"].as_array().unwrap().iter();
    for warning in test_plan["warnings"].as_array().unwrap() {
        let text = warning["message"].as_str().unwrap();
        assert!(!text.contains(root_text), "{warning}");
    }
    let warned = warnings
        .filter(|warning| warning["file"] == "crates/kiosk/src/factory.rs")
        .map(|warning| warning["message"].as_str().unwrap())
        .collect::<Vec<_>>();
    let message = "`limit` may be the one that crates/tally/src/config.rs declares. What it is \
                   written on does not lead to a file, so no dependency edge is drawn. This test \
                   plan follows the link";
    assert_eq!(warned, [message]);
    let used = report(&root, &["dead-exports", file]);
    let results = used["results"].as_array().unwrap();
    let limit = results.iter().find(|item| item["name"] == "limit").unwrap();
    assert_eq!(limit["importerCount"], 3);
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

#[test]
fn a_module_does_not_hide_a_glob_reexported_function_from_its_caller() {
    let root = fixture("rust-glob-value");
    let found = report(&root, &["dead-exports", "src/lantern/prism.rs"]);
    assert_eq!(
        found["results"],
        serde_json::json!([
            {"name": "ember", "referenced": false, "importerCount": 0},
            {"name": "prism", "referenced": true, "importerCount": 1}
        ])
    );
    assert_eq!(found["anyDead"], true);
    assert_eq!(found["partial"], false);
}
