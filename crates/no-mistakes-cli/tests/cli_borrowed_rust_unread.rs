//! Every query about name references says what unread code could add, and a path
//! in a macro only gets the argument of its own parameter.
use crate::cli_borrowed_rust_files::unreadable_fixture;
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};
use std::path::Path;

fn query_at(root: &Path, args: &[&str]) -> std::process::Output {
    let mut full = args.to_vec();
    full.extend(["--root", root.to_str().unwrap()]);
    run(&full)
}

fn query(root: &str, args: &[&str]) -> std::process::Output {
    query_at(&fixture(root), args)
}

fn report_at(root: &Path, args: &[&str]) -> Value {
    let output = query_at(root, &[args, &["--format", "json"]].concat());
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn report(root: &str, args: &[&str]) -> Value {
    report_at(&fixture(root), args)
}

fn impact(root: &str, file: &str, symbol: &str) -> Value {
    let mode = ["symbols", file, "--mode", "signature-impact", "--symbol"];
    report(root, &[&mode[..], &[symbol]].concat())
}

fn unread_warnings(impact: &Value) -> Vec<&str> {
    let warnings = impact["warnings"].as_array().unwrap().iter();
    let unread = warnings.filter(|warning| warning["type"] == "unread-include");
    unread
        .map(|warning| warning["message"].as_str().unwrap())
        .collect()
}

const UNREAD: &str = "borrowed-rust-files-unread";
const HOST: &str = "crates/host/src/helper.rs";
const PART: &str = "line 3: may compile a file of another package whose path ends in `/part.rs`";

#[test]
fn signature_impact_names_the_code_that_could_hold_a_caller() {
    let expected = format!("Callers and tests can be missing. crates/host/src/lib.rs: {PART}");
    let assist = impact(UNREAD, HOST, "assist");
    assert_eq!(assist["productionCallers"], json!([]));
    assert_eq!(unread_warnings(&assist), [expected.as_str()]);
    let args = ["--mode", "signature-impact", "--symbol", "assist"];
    let human = [&["symbols", HOST][..], &args, &["--format", "human"]].concat();
    let human = stdout(&query(UNREAD, &human));
    assert!(
        human.contains(&format!("Warning [unread-include]: {expected}")),
        "{human}"
    );
    // The one caller is known, but `part.rs` can call that caller.
    let base = impact(UNREAD, HOST, "base");
    assert_eq!(
        base["productionCallers"][0]["file"],
        "crates/host/src/relay.rs"
    );
    assert!(
        unread_warnings(&base).contains(&expected.as_str()),
        "{base}"
    );
    // `alone.rs` names it, but no unread include can take that file.
    assert!(unread_warnings(&impact(UNREAD, HOST, "note")).is_empty());
}

#[test]
fn signature_impact_names_a_reexport_that_cannot_be_followed() {
    let root = "borrowed-rust-files-reexported";
    let found = impact(root, "crates/macroed/src/helper.rs", "HiddenItem");
    let warnings = unread_warnings(&found);
    assert_eq!(warnings.len(), 1, "{found}");
    assert!(
        warnings[0].contains("crates/kit/src/by_macroed.rs"),
        "{found}"
    );
}

#[test]
fn a_known_use_does_not_hide_an_unread_one() {
    let unread =
        json!([{ "file": "crates/host/src/lib.rs", "reason": "unread-include", "message": PART }]);
    let sites = report(UNREAD, &["call-sites", HOST, "join"]);
    assert_eq!(sites["callSites"].as_array().unwrap().len(), 1, "{sites}");
    assert_eq!(sites["callSites"][0]["file"], "crates/host/tests/flow.rs");
    assert_eq!(sites["partial"], true);
    assert_eq!(sites["incompleteFiles"], unread);
    // The count can be too low. The export is used either way.
    let dead = report(UNREAD, &["dead-exports", HOST, "join"]);
    assert_eq!(
        dead["results"],
        json!([{ "name": "join", "referenced": true, "importerCount": 1 }])
    );
    assert_eq!(dead["incompleteFiles"], unread);
    // Unread code cannot use this one, and every use is known.
    let other = report(UNREAD, &["call-sites", HOST, "other"]);
    assert_eq!(other["callSites"].as_array().unwrap().len(), 1, "{other}");
    assert_eq!(other["partial"], false, "{other}");
}

const ARGUMENTS: &str = "borrowed-rust-files-arguments";

/// What a file of `kit` depends on, and the unread code that is reported.
fn links(file: &str) -> (Vec<String>, Vec<String>) {
    let file = format!("crates/kit/src/{file}.rs");
    let found = report(ARGUMENTS, &["dependencies", &file, "--depth", "1"]);
    let list = |field: &str, key: &str| {
        let all = found[field].as_array().unwrap().iter();
        all.map(|one| one[key].as_str().unwrap().to_string())
            .collect()
    };
    (list("files", "path"), list("diagnostics", "file"))
}

#[test]
fn a_path_only_gets_the_argument_of_its_parameter() {
    let host = vec!["crates/host/src/helper.rs".to_string()];
    let taken = [
        "alpha",
        "real",
        "one",
        "two",
        "group/pair",
        "ruled",
        "computed",
        "by_literal",
    ];
    for file in taken {
        assert_eq!(links(file), (host.clone(), vec![]), "{file}");
    }
    // Another argument of the call, the name of a parameter, and nothing at all.
    for file in ["beta", "file", "literal"] {
        assert_eq!(links(file), (vec![], vec![]), "{file}");
    }
}

#[test]
fn what_a_macro_hands_to_itself_is_reported() {
    let unread = vec!["crates/muncher/src/lib.rs".to_string()];
    let helper = vec!["crates/muncher/src/helper.rs".to_string()];
    assert_eq!(links("first/munched"), (helper, unread.clone()));
    assert_eq!(links("second/munched"), (vec![], unread));
}

#[test]
fn an_outside_macro_in_the_body_of_a_local_one_is_reported() {
    for file in [
        "embedded", "handed", "stated", "relayed", "dotted", "hoarded", "later",
    ] {
        let unread = vec!["crates/wrapped/src/lib.rs".to_string()];
        assert_eq!(links(file), (vec![], unread), "{file}");
    }
    let helper = "crates/wrapped/src/helper.rs";
    let dead = report(ARGUMENTS, &["dead-exports", helper]);
    let rows = dead["results"].as_array().unwrap();
    assert!(!rows.is_empty(), "{dead}");
    for row in rows {
        let expected = (row["name"] != "unused").then_some(true);
        assert_eq!(row["uncertain"].as_bool(), expected, "{row}");
    }
}

#[test]
fn a_macro_that_another_macro_writes_is_reported() {
    let unread = vec!["crates/wrapped/src/lib.rs".to_string()];
    assert_eq!(links("generated"), (vec![], unread));
}

#[test]
fn an_outside_macro_in_an_unlisted_package_is_reported() {
    let (_, unread) = links("strayed");
    assert_eq!(unread, ["crates/stray/src/lib.rs"]);
}

const ANYWHERE: &str = "borrowed-rust-files-anywhere";

#[test]
fn an_include_of_any_file_only_counts_where_it_is_likely() {
    let gaps = |package: &str, file: &str, name: &str| {
        let file = format!("crates/{package}/src/{file}.rs");
        let dead = report(ANYWHERE, &["dead-exports", &file, name]);
        let gaps = dead["incompleteFiles"].as_array().unwrap().iter();
        let gaps: Vec<_> = gaps
            .map(|gap| gap["file"].as_str().unwrap().to_string())
            .collect();
        (dead["results"][0].clone(), gaps)
    };
    let (close, unread) = gaps("near", "nearby", "close");
    assert_eq!(close["referenced"], true, "{close}");
    assert_eq!(unread, ["crates/near/src/lib.rs"]);
    let (shared, unread) = gaps("host", "helper", "shared");
    assert_eq!(shared["referenced"], true, "{shared}");
    assert!(unread.is_empty(), "{unread:?}");
    let (lonely, unread) = gaps("host", "helper", "lonely");
    assert_eq!(lonely["uncertain"], true, "{lonely}");
    assert!(
        unread.contains(&"crates/odd/src/lib.rs".to_string()),
        "{unread:?}"
    );
}

#[test]
fn a_line_that_two_packages_expand_is_reported_once() {
    let found = report(ANYWHERE, &["dependencies", "crates/kit/src/spread.rs"]);
    let gaps = found["diagnostics"].as_array().unwrap().iter();
    let maker = gaps.filter(|gap| gap["file"] == "crates/maker/src/lib.rs");
    assert_eq!(maker.count(), 1, "{found}");
}

#[test]
fn the_file_with_an_unread_include_has_incomplete_dependencies() {
    let gaps = |root: &str, file: &str| {
        let found = report(root, &["dependencies", file]);
        let gaps = found["diagnostics"].as_array().unwrap().iter();
        let gaps = gaps.map(|gap| gap["file"].as_str().unwrap().to_string());
        gaps.collect::<Vec<_>>()
    };
    let lib = "crates/host/src/lib.rs";
    assert_eq!(gaps(UNREAD, lib), [lib]);
    // It is reached from `above`.
    assert_eq!(gaps(UNREAD, "crates/above/src/lib.rs"), [lib]);
    assert!(gaps(UNREAD, HOST).is_empty());
    // The macro is in `maker`, and `one` ends up with the include.
    let maker = "crates/maker/src/lib.rs".to_string();
    assert!(gaps(ANYWHERE, "crates/one/src/lib.rs").contains(&maker));
}

#[test]
fn an_includer_can_use_what_an_unread_include_declares() {
    let file = "crates/kit/src/part.rs";
    let unread =
        json!([{ "file": "crates/host/src/lib.rs", "reason": "unread-include", "message": PART }]);
    let warning = format!("Callers and tests can be missing. crates/host/src/lib.rs: {PART}");
    for name in ["decl", "raise"] {
        let output = query(UNREAD, &["dead-exports", file, name, "--format", "json"]);
        assert_eq!(output.status.code(), Some(0), "{name}");
        let dead: Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(dead["results"][0]["uncertain"], true, "{dead}");
        assert_eq!(dead["incompleteFiles"], unread, "{dead}");
    }
    let other = "crates/kit/src/known/part.rs";
    for (file, name, known) in [(file, "decl", 0), (other, "called", 1)] {
        let sites = report(UNREAD, &["call-sites", file, name]);
        assert_eq!(sites["callSites"].as_array().unwrap().len(), known);
        assert_eq!(sites["incompleteFiles"], unread, "{sites}");
        let impact = impact(UNREAD, file, name);
        let callers = impact["productionCallers"].as_array().unwrap();
        assert_eq!(callers.len(), known, "{impact}");
        assert!(unread_warnings(&impact).contains(&warning.as_str()));
    }
    let spare = report(UNREAD, &["dead-exports", file, "spare"]);
    assert_eq!(spare["anyDead"], true, "{spare}");
    assert_eq!(spare["partial"], false, "{spare}");
}

#[test]
fn impacted_checks_select_the_same_cargo_tests_as_a_plan() {
    let files = |found: &Value, list: &str, key: &str| {
        let all = found[list].as_array().unwrap().iter();
        let all = all.flat_map(|one| match &one[key] {
            Value::Array(files) => files.clone(),
            file => vec![file.clone()],
        });
        let all = all.map(|file| file.as_str().unwrap().to_string());
        all.collect::<std::collections::BTreeSet<_>>()
    };
    let unreadable = unreadable_fixture();
    let part = "crates/kit/src/part.rs";
    let changed = [
        (unreadable.path().to_path_buf(), part),
        (fixture(UNREAD), part),
        (fixture(ARGUMENTS), "crates/kit/src/embedded.rs"),
        (fixture("borrowed-rust-files"), "crates/kit/src/moved.rs"),
    ];
    for (root, file) in &changed {
        let plan = report_at(
            root,
            &[
                "tests",
                "plan",
                "cargo",
                "--full-suite-threshold=off",
                "--changed-file",
                file,
            ],
        );
        let checks = report_at(root, &["impacted-checks", file]);
        let expected = files(&plan, "selected_tests", "test_file");
        let selected = files(&checks, "checks", "files");
        assert_eq!(selected, expected, "{}", root.display());
    }
    let unreadable = report_at(unreadable.path(), &["impacted-checks", part]);
    let odd = "crates/odd/tests/flow.rs";
    assert!(files(&unreadable, "checks", "files").contains(odd));
}
