use std::path::PathBuf;
use std::process::{Command, Output};

fn fixture_root() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/sql-relations/fixture"),
    )
}

/// Run inside the fixture with a relative root, as a user at a project root does.
fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(fixture_root())
        .args(["sql-relations", "--root", "."])
        .args(args)
        .output()
        .expect("no-mistakes should run")
}

fn stdout(output: &Output) -> String {
    assert!(
        output.status.success(),
        "stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout.clone()).expect("stdout should be utf8")
}

const TAGS: [&str; 4] = [
    "--sql-tag",
    "@example/db#sql",
    "--sql-tag",
    "sql-template-strings#default",
];

fn report(args: &[&str]) -> serde_json::Value {
    let mut all = TAGS.to_vec();
    all.extend(args);
    all.push("--json");
    serde_json::from_str(&stdout(&run(&all))).unwrap()
}

fn rows(report: &serde_json::Value, key: &str, fields: &[&str]) -> Vec<String> {
    report[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            fields
                .iter()
                .map(|field| match &row[field] {
                    serde_json::Value::String(text) => text.clone(),
                    other => other.to_string(),
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

#[test]
fn every_template_form_reports_its_relations_or_why_not() {
    let mut args = TAGS.to_vec();
    args.extend([
        "commonjs/early-return.js",
        "src/appended-fragments.ts",
        "src/appends.ts",
        "src/block-appends.ts",
        "src/broken.ts",
        "src/clean.ts",
        "src/comma.ts",
        "src/completions.ts",
        "src/conditions.ts",
        "src/ddl.ts",
        "src/dom.ts",
        "src/escapes.ts",
        "src/finishes-name.ts",
        "src/forms.ts",
        "src/fragments.ts",
        "src/holders.ts",
        "src/holes.ts",
        "src/issue-rows.ts",
        "src/known.ts",
        "src/leading.ts",
        "src/members.ts",
        "src/next-line.ts",
        "src/names.ts",
        "src/names-before.ts",
        "src/reassigned.ts",
        "src/receivers.ts",
        "src/renames.ts",
        "src/spellings.ts",
        "src/split-dynamic.ts",
        "src/split-statement.ts",
        "src/statements.ts",
        "src/trust.ts",
        "src/unread-appends.ts",
        "src/unread-blocks.ts",
        "src/unread-names.ts",
        "src/unread-positions.ts",
        "query.sql",
        "missing.ts",
        "--format",
        "human",
    ]);
    let text = stdout(&run(&args));

    insta::with_settings!({ snapshot_path => "common/snapshots", prepend_module_to_snapshot => false }, {
        insta::assert_snapshot!("sql_relations_human", text);
    });
}

#[test]
fn requested_relations_match_by_parsed_name_and_keep_every_gap() {
    let kept = |names: &[&str]| {
        let mut args = vec!["src/matching.ts"];
        for name in names {
            args.extend(["--relation", name]);
        }
        let report = report(&args);
        assert_eq!(
            rows(&report, "unresolved", &["line", "reason"]),
            ["8 unparsed-template"]
        );
        rows(&report, "relations", &["line", "relation", "access"])
    };

    assert_eq!(
        kept(&["ITEMS"]),
        ["3 items read", "4 public.items read", "5 other.items read"]
    );
    assert_eq!(
        kept(&["public.items"]),
        ["3 items read", "4 public.items read"]
    );
    assert_eq!(kept(&["\"Items\""]), ["6 \"Items\" read"]);
    assert_eq!(kept(&["absent", "tags"]), ["7 tags read"]);
}

#[test]
fn paths_keep_a_file_whose_only_row_is_unresolved() {
    let mut args = TAGS.to_vec();
    args.extend(["src/matching.ts", "missing.ts", "src/clean.ts"]);
    args.extend(["--format", "paths"]);
    assert_eq!(stdout(&run(&args)), "missing.ts\nsrc/matching.ts\n");
}

#[test]
fn a_request_without_a_usable_tag_or_relation_fails() {
    for args in [
        &["src/matching.ts"][..],
        &["src/matching.ts", "--sql-tag", "sql"],
        &[
            "src/matching.ts",
            "--sql-tag",
            "db#sql",
            "--relation",
            "a.b.c",
        ],
        &["src/matching.ts", "--sql-tag", "db#sql", "--relation", ""],
    ] {
        assert!(!run(args).status.success(), "{args:?}");
    }
}
