use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn query(args: &[&str]) -> Value {
    query_fixture("rust-symbol-recall", args)
}

fn query_fixture(fixture: &str, args: &[&str]) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(fixture);
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .args(["--format", "json", "--root"])
        .arg(root)
        .output()
        .expect("run symbol query");
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).expect("JSON report")
}

#[test]
fn receiver_warnings_respect_package_reach_without_guessing_edges() {
    for (name, source) in [
        ("len", "client/src/lib.rs"),
        ("approved", "client/src/lib.rs"),
        ("inspect", "ledger/src/record/audit.rs"),
        ("valid", "ledger/src/record/audit.rs"),
    ] {
        let report = query(&["dependents", &format!("ledger/src/record.rs#{name}")]);
        assert_eq!(report["files"], serde_json::json!([]), "{report}");
        let gaps = report["diagnostics"].as_array().expect("diagnostics");
        assert_eq!(gaps.len(), 1, "{report}");
        assert_eq!(gaps[0]["kind"], "unplaced-rust-name");
        assert_eq!(gaps[0]["file"], source);
    }
}

#[test]
fn original_type_reaches_alias_impl_across_files() {
    let file = "ledger/src/aliases.rs";
    for member in ["load", "internal_new"] {
        let sites = query(&["call-sites", file, member]);
        assert_eq!(
            sites["callSites"][0]["file"], "ledger/src/from_record.rs",
            "{sites}"
        );
        let impact = query(&[
            "symbols",
            file,
            "--mode",
            "signature-impact",
            "--symbol",
            member,
        ]);
        assert_eq!(
            impact["productionCallers"][0]["file"], "ledger/src/from_record.rs",
            "{impact}"
        );
    }
    assert_eq!(query(&["dead-exports", file, "load"])["anyDead"], false);
}

#[test]
fn inline_aliases_resolve_in_their_declaring_modules() {
    for (file, expected, unrelated) in [
        ("record", "ledger/src/first.rs", "ledger/src/second.rs"),
        ("archive", "ledger/src/second.rs", "ledger/src/first.rs"),
    ] {
        let report = query(&["dependents", &format!("ledger/src/{file}.rs#open")]);
        let files = report["files"].as_array().expect("files");
        assert!(files.iter().any(|f| f["path"] == expected), "{report}");
        assert!(!files.iter().any(|f| f["path"] == unrelated), "{report}");
    }
}

#[test]
fn constant_pattern_keeps_callers_despite_associated_function_name() {
    let report = query(&["dependents", "ledger/src/collisions.rs#STEP"]);
    assert!(
        report["files"]
            .as_array()
            .expect("files")
            .iter()
            .any(|f| f["path"] == "ledger/src/use_scale.rs"),
        "{report}"
    );
}

#[test]
fn conditional_alias_keeps_each_configurations_owner() {
    for file in ["record", "archive"] {
        let report = query(&["dependents", &format!("ledger/src/{file}.rs#open")]);
        let files = report["files"].as_array().expect("files");
        assert!(
            files.iter().any(|f| f["path"] == "ledger/src/connect.rs"),
            "{report}"
        );
    }
}

#[test]
fn reversed_aliases_keep_the_shared_implementation() {
    let query = |args: &[&str]| query_fixture("rust-reversed-aliases", args);
    let report = query(&["dependents", "src/shared.rs#launch"]);
    let files = report["files"].as_array().expect("dependents");
    assert_eq!(files.len(), 1, "{report}");
    assert_eq!(files[0]["path"], "src/calls.rs");
    let sites = query(&["call-sites", "src/shared.rs", "launch"]);
    let impact = query(&[
        "symbols",
        "src/shared.rs",
        "--mode",
        "signature-impact",
        "--symbol",
        "launch",
    ]);
    for calls in [&sites["callSites"], &impact["productionCallers"]] {
        let calls = calls.as_array().expect("callers");
        assert!(!calls.is_empty(), "{sites} {impact}");
        assert!(
            calls.iter().all(|c| c["file"] == "src/calls.rs"),
            "{calls:?}"
        );
    }
}

#[test]
fn distinct_alias_specializations_have_separate_callers() {
    for kind in ["byte", "text"] {
        let report = query_fixture(
            "rust-reversed-aliases",
            &["dependents", &format!("src/{kind}.rs#open")],
        );
        let files = report["files"].as_array().expect("dependents");
        assert_eq!(files.len(), 1, "{report}");
        assert_eq!(files[0]["path"], format!("src/read_{kind}.rs"));
    }
}

#[test]
fn cyclic_aliases_warn_without_inventing_an_implementation_owner() {
    for (target, expected) in [
        (
            "src/shared.rs#launch",
            &["src/calls.rs", "src/indirect.rs", "src/longer.rs"][..],
        ),
        ("src/lib.rs#start", &["src/recursive.rs"][..]),
    ] {
        let report = query_fixture("rust-alias-cycle", &["dependents", target]);
        assert_eq!(report["files"], serde_json::json!([]), "{report}");
        let diagnostics = report["diagnostics"].as_array().expect("diagnostics");
        let mut callers = Vec::new();
        for diagnostic in diagnostics {
            assert_eq!(diagnostic["kind"], "unplaced-rust-name", "{report}");
            callers.push(diagnostic["file"].as_str().expect("caller"));
        }
        assert_eq!(callers, expected, "{report}");
    }
}

#[test]
fn computed_include_can_borrow_an_otherwise_unreachable_receiver() {
    let report = query_fixture(
        "rust-receiver-include",
        &["dependents", "host/src/lib.rs#measure"],
    );
    let diagnostics = report["diagnostics"].as_array().expect("diagnostics");
    assert!(
        diagnostics
            .iter()
            .any(|d| d["kind"] == "unplaced-rust-name" && d["file"] == "consumer/src/reader.rs"),
        "{report}"
    );
}

#[test]
fn specialization_arguments_keep_callers_across_spellings() {
    let query = |args: &[&str]| query_fixture("rust-specialization-arguments", args);
    let file = "src/methods.rs";
    for (member, caller) in [
        ("open", "src/calls.rs"),
        ("read", "src/constant.rs"),
        ("unlock", "src/renamed.rs"),
    ] {
        let report = query(&["dependents", &format!("{file}#{member}")]);
        assert_eq!(report["files"][0]["path"], caller, "{report}");
        let sites = query(&["call-sites", file, member]);
        let impact = query(&[
            "symbols",
            file,
            "--mode",
            "signature-impact",
            "--symbol",
            member,
        ]);
        assert_eq!(sites["callSites"][0]["file"], caller, "{sites}");
        assert_eq!(impact["productionCallers"][0]["file"], caller, "{impact}");
    }
}

#[test]
fn projected_alias_keeps_the_caller_of_the_associated_type_specialization() {
    let query = |args: &[&str]| query_fixture("rust-alias-forwarding", args);
    let file = "src/methods.rs";
    let deps = query(&["dependents", "src/methods.rs#open"]);
    let sites = query(&["call-sites", file, "open"]);
    let impact = query(&[
        "symbols",
        file,
        "--mode",
        "signature-impact",
        "--symbol",
        "open",
    ]);
    assert_eq!(deps["diagnostics"], serde_json::json!([]), "{deps}");
    assert_eq!(deps["files"].as_array().unwrap().len(), 1, "{deps}");
    assert_eq!(deps["files"][0]["path"], "src/calls.rs", "{deps}");
    assert_eq!(sites["callSites"][0]["file"], "src/calls.rs", "{sites}");
    assert_eq!(
        impact["productionCallers"][0]["file"], "src/calls.rs",
        "{impact}"
    );
}

#[test]
fn only_unchanged_alias_arguments_exclude_a_known_mismatch() {
    let sites = query_fixture(
        "rust-alias-forwarding",
        &["call-sites", "src/methods.rs", "check"],
    );
    let calls = sites["callSites"].as_array().expect("call sites");
    let files: Vec<_> = calls.iter().map(|c| c["file"].as_str().unwrap()).collect();
    // Rust reports one reference per caller file. Identity<String> is the
    // only caller here known to differ from Container<u8>.
    assert_eq!(
        files,
        [
            "src/borrowed.rs",
            "src/chained.rs",
            "src/defaulted.rs",
            "src/list.rs",
            "src/repeated.rs",
            "src/reverse.rs",
            "src/swapped.rs",
            "src/two.rs",
        ],
        "{sites}"
    );
}

#[test]
fn opaque_items_can_shadow_the_argument_on_either_side() {
    for symbol in ["src/methods.rs#from_macro", "src/generated.rs#generated"] {
        let report = query_fixture("rust-alias-forwarding", &["dependents", symbol]);
        assert_eq!(report["files"][0]["path"], "src/via_macro.rs", "{report}");
    }
}
