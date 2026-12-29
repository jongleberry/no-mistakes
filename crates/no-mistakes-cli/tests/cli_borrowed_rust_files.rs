//! A package can compile a file from the folder of another one. The names in that
//! file are then the package's own.
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};
use std::path::Path;

fn query(root: &Path, args: &[&str]) -> std::process::Output {
    let mut full = args.to_vec();
    full.extend(["--root", root.to_str().unwrap()]);
    run(&full)
}

fn stderr(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn lines(root: &Path, args: &[&str]) -> Vec<String> {
    let output = query(root, args);
    assert!(output.status.success(), "{}", stderr(&output));
    stdout(&output).lines().map(str::to_string).collect()
}

fn direct(root: &Path, file: &str) -> Vec<String> {
    let args = ["dependencies", file, "--depth", "1", "--format", "paths"];
    lines(root, &args)
}

fn planned(root: &Path, file: &str) -> Vec<String> {
    let plan = [
        "tests",
        "plan",
        "cargo",
        "--full-suite-threshold=off",
        "--changed-file",
        file,
    ];
    lines(root, &[&plan[..], &["--format", "paths"]].concat())
}

/// The exit code and the report of `dead-exports`.
fn dead_exports(root: &Path, file: &str, names: &[&str]) -> (Option<i32>, Value) {
    let args = [&["dead-exports", file], names, &["--format", "json"]].concat();
    let output = query(root, &args);
    let report = serde_json::from_str(&stdout(&output)).unwrap();
    (output.status.code(), report)
}

#[test]
fn names_follow_the_package_that_compiles_the_file() {
    let root = fixture("borrowed-rust-files");
    let compiled = [
        // Macros.
        ("again", "host"),
        ("chosen", "host"),
        ("chosen_include", "host"),
        ("fixed", "host"),
        ("forwarded", "host"),
        ("grouped", "host"),
        ("joined", "host"),
        ("manifest", "host"),
        ("named", "host"),
        ("passed", "host"),
        ("shared", "host"),
        // Attributes.
        ("always", "dock"),
        ("from_block", "dock"),
        ("moved", "dock"),
        // Files with a syntax error, not listed and listed.
        ("by_loner", "host"),
        ("by_torn", "torn"),
    ];
    for (file, package) in compiled {
        assert_eq!(
            direct(&root, &format!("crates/kit/src/{file}.rs")),
            [format!("crates/{package}/src/helper.rs")],
            "{file}"
        );
    }
    // `loner` is not listed, but its dependency leads to the declaration.
    let linked = ["dependencies", "crates/kit/src/by_loner.rs"];
    assert!(!stderr(&query(&root, &linked)).contains("may be incomplete"));
    let nobody = direct(&root, "crates/kit/src/alone.rs");
    assert!(nobody.is_empty(), "{nobody:?}");
}

#[test]
fn a_plan_selects_the_tests_of_each_package_that_compiles_the_file() {
    let root = fixture("borrowed-rust-files");
    let compiled = [
        ("shared", "host"),
        ("from_block", "dock"),
        ("moved", "dock"),
        ("both", "dock"),
        ("by_torn", "torn"),
    ];
    for (file, package) in compiled {
        let found = planned(&root, &format!("crates/kit/src/{file}.rs"));
        let own = "crates/kit/tests/own.rs".to_string();
        let borrower = format!("crates/{package}/tests/flow.rs");
        assert!(found.contains(&own), "{file}: {found:?}");
        assert!(found.contains(&borrower), "{file}: {found:?}");
    }
    // The plan knows from the attribute that only `dock` compiles this one.
    let found = planned(&root, "crates/kit/src/always.rs");
    assert!(found.contains(&"crates/dock/tests/flow.rs".to_string()));
    assert!(!found.contains(&"crates/kit/tests/own.rs".to_string()));
    let found = planned(&root, "crates/kit/src/alone.rs");
    let unrelated = |path: &String| path.contains("/dock/") || path.contains("/torn/");
    assert!(!found.iter().any(unrelated), "{found:?}");
}

/// `binary.rs` of `odd` is not text. It is saved under another name because
/// CodeQL panics on a module of a Cargo package that it cannot read.
pub fn unreadable_fixture() -> tempfile::TempDir {
    let source = fixture("borrowed-rust-files-unreadable");
    let copy = crate::saved_fixture::materialize_path(&source);
    let binary = copy.path().join("crates/odd/src/binary.rs");
    std::fs::rename(binary.with_extension("rs.fixture"), binary).unwrap();
    copy
}

#[test]
fn a_plan_selects_the_tests_of_a_package_with_an_unreadable_file() {
    // What `binary.rs` compiles is not known.
    let root = unreadable_fixture();
    let odd = "crates/odd/tests/flow.rs".to_string();
    let found = planned(root.path(), "crates/kit/src/part.rs");
    assert!(found.contains(&odd), "{found:?}");
    assert!(!found.contains(&"crates/other/tests/flow.rs".to_string()));
}

#[test]
fn an_export_that_only_a_borrowed_file_uses_is_not_dead() {
    let root = fixture("borrowed-rust-files");
    for package in ["dock", "host", "torn"] {
        let file = format!("crates/{package}/src/helper.rs");
        let (code, report) = dead_exports(&root, &file, &["assist"]);
        assert_eq!(code, Some(0), "{report}");
        assert_eq!(report["results"][0]["referenced"], true, "{report}");
        assert_eq!(report["partial"], false, "{report}");
    }
    let (code, report) = dead_exports(&root, "crates/other/src/helper.rs", &["assist"]);
    assert_eq!(code, Some(1));
    assert_eq!(
        report["results"],
        json!([{ "name": "assist", "referenced": false, "importerCount": 0 }])
    );
}

#[test]
fn an_export_that_an_unread_include_can_use_is_uncertain() {
    let root = fixture("borrowed-rust-files-unread");
    let ends = |line: u32, ending: &str| {
        format!("line {line}: may compile a file of another package whose path ends in `{ending}`")
    };
    let torn = "the file is not valid Rust, and it names `by_torn.rs`".to_string();
    let unread = [
        ("host", "assist", ends(3, "/part.rs")),
        ("embed", "attach", ends(3, "/kit/src/embedded.rs")),
        ("writer", "write", ends(5, "/kit/src/quoted.rs")),
        ("torn", "mend", torn),
    ];
    for (package, name, message) in unread {
        let file = format!("crates/{package}/src/helper.rs");
        let (code, report) = dead_exports(&root, &file, &[name]);
        assert_eq!(code, Some(0), "{report}");
        let expected = json!({
            "file": file,
            "results": [
                { "name": name, "referenced": false, "importerCount": 0, "uncertain": true }
            ],
            "anyDead": false,
            "partial": true,
            "incompleteFiles": [{
                "file": format!("crates/{package}/src/lib.rs"),
                "reason": "unread-include",
                "message": message,
            }],
        });
        assert_eq!(report, expected);
    }
}

#[test]
fn a_reexport_that_an_unread_include_can_reach_is_uncertain() {
    // The crate root of each package has `pub use helper::*`.
    let root = fixture("borrowed-rust-files-unread-reexported");
    let unread = [
        ("filled", "FilledItem"),
        ("folder", "GlobItem"),
        ("outside", "OutsideItem"),
        ("quoted", "QuotedItem"),
        ("torn", "TornItem"),
        // Without a `use` that names the item.
        ("folder", "bare"),
        ("folder", "SuperItem"),
        ("folder", "written_out"),
        ("quoted", "quoted_path"),
        // In a module below the file.
        ("folder", "InnerItem"),
    ];
    for (package, name) in unread {
        let helper = format!("crates/{package}/src/helper.rs");
        let (code, report) = dead_exports(&root, &helper, &[name]);
        assert_eq!(code, Some(0), "{report}");
        assert_eq!(
            report["results"],
            json!([{ "name": name, "referenced": false, "importerCount": 0, "uncertain": true }])
        );
        let gaps = report["incompleteFiles"].as_array().unwrap();
        assert_eq!(gaps.len(), 1, "{report}");
        assert_eq!(gaps[0]["file"], format!("crates/{package}/src/lib.rs"));
        assert_eq!(gaps[0]["reason"], "unread-include");
    }
    // `alone.rs` uses that name, but no unread include can take the file.
    for package in ["filled", "folder", "outside", "quoted", "torn"] {
        let helper = format!("crates/{package}/src/helper.rs");
        let (code, report) = dead_exports(&root, &helper, &["UnusedItem"]);
        assert_eq!(code, Some(1), "{report}");
        assert_eq!(report["partial"], false, "{report}");
    }
}

#[test]
fn a_module_below_an_unread_include_comes_with_it() {
    let root = fixture("borrowed-rust-files-unread-reexported");
    let args = [
        "dependencies",
        "crates/kit/src/inner.rs",
        "--format",
        "json",
    ];
    let report: Value = serde_json::from_str(&stdout(&query(&root, &args))).unwrap();
    assert_eq!(report["files"], json!([]));
    assert_eq!(report["diagnostics"][0]["file"], "crates/folder/src/lib.rs");
    let found = planned(&root, "crates/kit/src/inner.rs");
    assert!(
        found.contains(&"crates/folder/tests/flow.rs".to_string()),
        "{found:?}"
    );
}

#[test]
fn an_unread_include_leaves_other_exports_alone() {
    let root = fixture("borrowed-rust-files-unread");
    let helper = "crates/host/src/helper.rs";
    // `alone.rs` calls it, but no unread include can take that file.
    let (code, report) = dead_exports(&root, helper, &["note"]);
    assert_eq!(code, Some(1), "{report}");
    assert_eq!(report["partial"], false, "{report}");
    let paths = query(&root, &["dead-exports", helper, "--format", "paths"]);
    assert_eq!(stdout(&paths), "note\n");
    let human = query(&root, &["dead-exports", helper, "--format", "human"]);
    let human = stdout(&human);
    assert!(
        human.contains("assist: no known use, but one cannot be ruled out"),
        "{human}"
    );
    let sites = query(&root, &["call-sites", helper, "assist", "--format", "json"]);
    let sites: Value = serde_json::from_str(&stdout(&sites)).unwrap();
    assert_eq!(sites["callSites"], json!([]));
    assert_eq!(sites["incompleteFiles"][0]["reason"], "unread-include");
}

#[test]
fn a_graph_says_which_include_it_could_not_read() {
    let root = fixture("borrowed-rust-files-unread");
    let report = |command: &str, file: &str| {
        let output = query(&root, &[command, file, "--format", "json"]);
        let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
        (report, stderr(&output))
    };
    let (part, warning) = report("dependencies", "crates/kit/src/part.rs");
    assert_eq!(part["files"], json!([]));
    let gaps = part["diagnostics"].as_array().unwrap();
    assert_eq!(gaps.len(), 1, "{part}");
    assert_eq!(gaps[0]["kind"], "unread-rust-include");
    assert_eq!(gaps[0]["file"], "crates/host/src/lib.rs");
    assert!(
        warning.contains("Rust dependencies may be incomplete"),
        "{warning}"
    );
    let (alone, _) = report("dependencies", "crates/kit/src/alone.rs");
    assert_eq!(alone["diagnostics"], json!([]));
    // Any file can be the one that uses this.
    let (helper, _) = report("dependents", "crates/host/src/helper.rs");
    assert_eq!(helper["diagnostics"].as_array().unwrap().len(), 4);
}

#[test]
fn a_plan_selects_the_tests_that_an_unread_include_can_concern() {
    let root = fixture("borrowed-rust-files-unread");
    let torn = "crates/torn/tests/flow.rs".to_string();
    assert!(planned(&root, "crates/kit/src/by_torn.rs").contains(&torn));
    assert!(!planned(&root, "crates/kit/src/alone.rs").contains(&torn));
}

#[test]
fn a_reexported_name_leads_to_its_declaration() {
    let root = fixture("borrowed-rust-files-reexported");
    // Through the crate root to the declaration, and to the root itself.
    let through =
        |package: &str| ["helper", "lib"].map(|file| format!("crates/{package}/src/{file}.rs"));
    for package in ["globbed", "named"] {
        for form in ["cond", "expanded", "joined"] {
            let file = format!("crates/kit/src/{package}/{form}.rs");
            assert_eq!(direct(&root, &file), through(package), "{file}");
        }
    }
    for file in ["globbed/src/unix/stand_in", "kit/src/globbed/in_function"] {
        let found = direct(&root, &format!("crates/{file}.rs"));
        assert_eq!(found, through("globbed"), "{file}");
    }
    // `super` in an inline module that only a macro body holds.
    let nested = direct(&root, "crates/kit/src/globbed/nested.rs");
    assert_eq!(nested, ["crates/globbed/src/lib.rs"]);
}

#[test]
fn an_export_that_a_borrowed_file_takes_from_the_crate_root_is_not_dead() {
    let root = fixture("borrowed-rust-files-reexported");
    let used = ["CondItem", "ExpandedItem", "JoinedItem"];
    let dead = |file: &str, names: &[&str]| {
        let (code, report) = dead_exports(&root, file, names);
        assert_eq!(report["partial"], false, "{report}");
        code
    };
    let globbed = "crates/globbed/src/helper.rs";
    assert_eq!(dead(globbed, &used), Some(0));
    assert_eq!(dead(globbed, &["FunctionItem", "StandInItem"]), Some(0));
    assert_eq!(dead(globbed, &["UnusedItem"]), Some(1));
    assert_eq!(dead("crates/named/src/helper.rs", &used), Some(0));
    // An item of the crate root itself.
    assert_eq!(dead("crates/globbed/src/lib.rs", &["rooted"]), Some(0));
}

#[test]
fn a_reexport_that_cannot_be_followed_is_reported() {
    let root = fixture("borrowed-rust-files-reexported");
    let helper = "crates/macroed/src/helper.rs";
    // `distant` is not listed, and a macro writes the re-export of `macroed`.
    let lost = [
        ("macroed", "HiddenItem", "`HiddenItem`, `written_out`"),
        ("macroed", "written_out", "`HiddenItem`, `written_out`"),
        ("distant", "DistantItem", "`DistantItem`"),
    ];
    for (package, name, names) in lost {
        let file = format!("crates/kit/src/by_{package}.rs");
        let message = format!(
            "package `crates/{package}` compiles this file, and its code does not show where it declares {names}"
        );
        let (code, report) = dead_exports(&root, helper, &[name]);
        assert_eq!(code, Some(0), "{report}");
        assert_eq!(report["results"][0]["uncertain"], true, "{report}");
        assert_eq!(
            report["incompleteFiles"],
            json!([{ "file": file, "reason": "unread-include", "message": message }])
        );
        let output = query(&root, &["dependencies", &file, "--format", "json"]);
        let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(report["diagnostics"][0]["detail"], message, "{report}");
        assert_eq!(report["diagnostics"].as_array().unwrap().len(), 1);
    }
    let (code, report) = dead_exports(&root, helper, &["UnusedItem"]);
    assert_eq!(code, Some(1), "{report}");
    assert_eq!(report["partial"], false, "{report}");
}

#[test]
fn a_macro_is_only_called_where_it_is_known() {
    let root = fixture("borrowed-rust-files-reexported");
    let compiled = [
        // Both packages define `shared!`, and neither one exports it.
        ("for_one", "one/src/helper"),
        ("for_two", "two/src/helper"),
        // Both export `offered!`, and `user` depends on `one` only.
        ("offered_by_one", "user/src/tools"),
        ("offered_by_two", "two/src/helper"),
        // A macro defines the macro.
        ("made", "one/src/helper"),
        // A file of `kit` that `one` compiles calls it.
        ("deep", "one/src/helper"),
    ];
    for (file, declares) in compiled {
        let found = direct(&root, &format!("crates/kit/src/{file}.rs"));
        assert_eq!(found, [format!("crates/{declares}.rs")], "{file}");
    }
}
