use std::path::PathBuf;
use std::process::{Command, Output};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
}

fn run(args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .output()
        .expect("no-mistakes should run")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout should be utf8")
}

#[test]
fn global_check_scans_unique_exports_project_roots_outside_root() {
    let root = fixture("unique-exports-outside-root/app");
    let output = run(&["check", "--root", root.to_str().unwrap(), "--json"]);

    assert_eq!(output.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let codebase = json["codebase"].as_array().unwrap();
    assert!(codebase
        .iter()
        .any(|finding| finding["exportName"] == "OutsideDuplicate"));
}

fn check_discovery_fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/check-discovery")
            .join(name)
            .join("fixture"),
    )
}

fn finding_files<'a>(report: &'a serde_json::Value, key: &str) -> Vec<&'a str> {
    let mut files: Vec<&str> = report[key]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|finding| finding["file"].as_str())
        .collect();
    files.sort_unstable();
    files
}

fn check_report(root: &std::path::Path, config: &str) -> serde_json::Value {
    let root = root.to_str().unwrap();
    let output = run(&["check", "--root", root, "--config", config, "--json"]);
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(
        report.get("incomplete").is_none(),
        "no missing-facts incomplete entries: {report}"
    );
    report
}

/// A path entry in `filesystem.skipDirectories` skips exactly that directory for
/// a fact rule and a filesystem rule, with and without Git. Neither
/// `web/generated` nor `other/web/gen` matches it, while the name entry `gen`
/// matches both `gen` folders. The graph rule keeps `web/gen` under both.
#[test]
fn check_skip_directories_entries_apply_to_every_rule_kind() {
    let saved = check_discovery_fixture("skip-path-entries");
    let git = crate::git_tracked_rule::materialize_tracked(&saved);
    let both = [
        "web/gen/reach.ts",
        "web/generated/reach.ts",
        "web/generated/c.ts",
        "web/generated/empty.ts",
    ];
    for root in [saved.as_path(), git.path()] {
        // A filesystem rule reads `gen/` as the top-level folder only.
        for (config, other) in [
            (".no-mistakes.yml", Some("other/web/gen/c.ts")),
            ("name.yml", None),
            ("slash.yml", Some("web/gen/empty.ts")),
        ] {
            let report = check_report(root, config);
            assert_eq!(finding_files(&report, "codebase"), ["src/b.ts"]);
            let mut expected = both.to_vec();
            expected.extend(other);
            expected.sort_unstable();
            assert_eq!(finding_files(&report, "rules"), expected, "{config}");
        }
    }
}

/// The names copied from `.gitignore` ignore negations, so `unique-exports`
/// does not narrow by them: the tracked `src/lib` is still checked.
#[test]
fn check_unique_exports_keeps_tracked_folders_named_in_gitignore() {
    let saved = check_discovery_fixture("skip-gitignore-names");
    let git = crate::git_tracked_rule::materialize_tracked(&saved);
    for root in [saved.as_path(), git.path()] {
        let report = check_report(root, ".no-mistakes.yml");
        assert_eq!(finding_files(&report, "codebase"), ["src/price.ts"]);
    }
}

/// A name entry does not drop a dependency under a folder that the rule's
/// project root or `include` names.
#[test]
fn check_dynamic_import_rule_keeps_folders_it_names() {
    let saved = check_discovery_fixture("skip-named-dynamic");
    let git = crate::git_tracked_rule::materialize_tracked(&saved);
    let cases: [(&str, &[&str]); 4] = [
        ("root.yml", &["web/gen/load.ts"]),
        ("path.yml", &["web/gen/load.ts"]),
        ("include.yml", &["web/gen/load.ts"]),
        ("outside.yml", &[]),
    ];
    for root in [saved.as_path(), git.path()] {
        for (config, expected) in cases {
            let report = check_report(root, config);
            let mut files = finding_files(&report, "rules");
            files.dedup();
            assert_eq!(files, expected, "{config}");
        }
    }
}

/// A path entry keeps what a rule names by a project root or `options.roots`,
/// what `include` names for `complexity` and `unique-exports` (not for a
/// filesystem rule, as in `include.yml`), and what a cross-file check links.
#[test]
fn check_skip_path_entry_keeps_named_and_linked_folders() {
    let saved = check_discovery_fixture("skip-named-folders");
    let git = crate::git_tracked_rule::materialize_tracked(&saved);
    let cases: [(&str, &str, &[&str]); 6] = [
        (
            "owned.yml",
            "rules",
            &["web/gen/c.ts", "web/gen/empty.ts", "web/gen/long.rs"],
        ),
        ("include.yml", "rules", &[]),
        ("braces.yml", "rules", &["src/worker.ts", "web/gen/c.ts"]),
        ("globstar.yml", "rules", &["web/gen/c.ts"]),
        ("unique.yml", "codebase", &["web/gen/total.ts"]),
        ("queues.yml", "queues", &[]),
    ];
    for root in [saved.as_path(), git.path()] {
        for (config, key, expected) in cases {
            let report = check_report(root, config);
            assert_eq!(finding_files(&report, key), expected, "{config}");
        }
    }
}

/// The rule's own `include` reopens a configured skipped folder and a built-in
/// one, so the duplicates there are reported.
#[test]
fn check_unique_exports_own_include_reopens_skipped_folders() {
    let saved = check_discovery_fixture("skip-path-entries");
    let git = crate::git_tracked_rule::materialize_tracked(&saved);
    for root in [saved.as_path(), git.path()] {
        for config in ["include.yml", "slash-include.yml"] {
            let report = check_report(root, config);
            // `fixtures/d.ts` sorts first, so it is the export the others repeat.
            assert_eq!(
                finding_files(&report, "codebase"),
                ["src/a.ts", "src/b.ts", "web/gen/dup.ts"],
                "{config}"
            );
        }
    }
}

/// A file another rule reopens through `include` enters the shared inventory
/// without the facts `unique-exports` would have requested for it; the rule
/// must leave it out instead of failing the run, and report nothing in it.
#[test]
fn check_skip_directories_reopened_file_does_not_break_unique_exports() {
    let root = check_discovery_fixture("skip-path-entries");
    let config = root.join("reopen.yml");
    let output = run(&[
        "check",
        "--root",
        root.to_str().unwrap(),
        "--config",
        config.to_str().unwrap(),
        "--json",
    ]);

    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(
        !json
            .as_object()
            .is_some_and(|report| report.contains_key("incomplete")),
        "no missing-facts incomplete entries: {json}"
    );
    assert_eq!(finding_files(&json, "codebase"), ["src/b.ts"]);
    // The reopening include still reports the file for the rule that reopens it.
    assert!(json["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["file"] == "web/gen/c.ts" && finding["rule"] == "complexity"));
}

#[test]
fn split_exports_share_the_imported_type_origin() {
    let root = fixture("unique-exports-split");
    let report = check_report(&root, ".no-mistakes.yml");
    assert_eq!(report["codebase"], serde_json::json!([]), "{report}");
    let strict = check_report(&root, "strict.yml");
    assert_eq!(
        finding_files(&strict, "codebase"),
        ["barrel.ts", "types.ts"]
    );
}

#[test]
fn split_exports_strict_findings_match_declarations() {
    let root = fixture("unique-exports-split-parity");
    let declared = check_report(&root.join("declaration"), ".no-mistakes.yml");
    let paired = check_report(&root.join("specifier"), ".no-mistakes.yml");
    assert_eq!(finding_files(&declared, "codebase"), ["view.ts"]);
    assert_eq!(paired["codebase"], declared["codebase"]);
}
