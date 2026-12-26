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
        &["src/matching.ts", "--executor-name", "runSql"],
        &["src/matching.ts", "--extra-executor-name", "runSql"],
        &["src/matching.ts", "--exclude-executor-name", "read"],
        &["src/matching.ts", "--executor-factory-name", "getClient"],
        &["src/matching.ts", "--executor-type-name", "DbClient"],
        &["src/matching.ts", "--import-specifier", "   "],
        &[
            "src/matching.ts",
            "--import-specifier",
            "@example/db",
            "--executor-name",
            "runSql",
            "--extra-executor-name",
            "otherSql",
        ],
    ] {
        assert!(!run(args).status.success(), "{args:?}");
    }
}

fn executors_root() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/sql-relations/executors-fixture"),
    )
}

fn run_executors(args: &[&str]) -> serde_json::Value {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(executors_root())
        .args(["sql-relations", "--root", "."])
        .args(args)
        .arg("--json")
        .output()
        .expect("no-mistakes should run");
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn named_executors_read_direct_aliased_scoped_and_unread_forms() {
    let found = run_executors(&[
        "src/direct.ts",
        "src/same-name-other.ts",
        "src/aliases-and-namespaces.ts",
        "src/scoped.ts",
        "src/unread.ts",
        "--import-specifier",
        "@example/db",
        "--executor-factory-name",
        "getClient",
        "--executor-type-name",
        "DbClient",
    ]);
    assert_eq!(
        rows(&found, "relations", &["file", "line", "relation", "access"]),
        [
            "src/aliases-and-namespaces.ts 6 items read",
            "src/aliases-and-namespaces.ts 7 orders read",
            "src/direct.ts 4 items read",
            "src/direct.ts 7 orders read",
            "src/direct.ts 8 accounts read",
            "src/direct.ts 10 items write",
            "src/direct.ts 13 events read",
            "src/direct.ts 15 items read",
            "src/direct.ts 15 orders read",
            "src/direct.ts 16 audit_log read",
            "src/direct.ts 17 items read",
            "src/direct.ts 19 items read",
            "src/same-name-other.ts 21 real_items read",
            "src/scoped.ts 6 items read",
            "src/scoped.ts 12 orders write",
            "src/unread.ts 14 items read",
        ],
        "{found:#?}"
    );
    assert_eq!(
        rows(&found, "qualifiers", &["file", "line", "qualifier"]),
        ["src/direct.ts 17 extra"],
        "{found:#?}"
    );
    assert_eq!(
        rows(&found, "unresolved", &["file", "line", "reason"]),
        [
            "src/direct.ts 11 unread-argument",
            "src/direct.ts 18 unread-statement",
            "src/direct.ts 19 unparsed-template",
            "src/unread.ts 12 unread-argument",
            "src/unread.ts 13 unread-argument",
            "src/unread.ts 14 unread-argument",
            "src/unread.ts 15 unread-argument",
            "src/unread.ts 16 unread-argument",
            "src/unread.ts 17 unread-argument",
            "src/unread.ts 20 unread-argument",
            "src/unread.ts 22 unread-argument",
        ],
        "{found:#?}"
    );
}

#[test]
fn executor_selection_flags_replace_extend_and_exclude_names() {
    let replaced = run_executors(&[
        "src/selection.ts",
        "--import-specifier",
        "@example/db",
        "--executor-name",
        "runCustom",
    ]);
    assert_eq!(
        rows(&replaced, "relations", &["line", "relation", "access"]),
        ["6 events read"]
    );

    let extended = run_executors(&[
        "src/selection.ts",
        "--import-specifier",
        "@example/db",
        "--extra-executor-name",
        "runCustom",
    ]);
    assert_eq!(
        rows(&extended, "relations", &["line", "relation", "access"]),
        ["4 items read", "5 orders read", "6 events read"]
    );

    let excluded = run_executors(&[
        "src/selection.ts",
        "--import-specifier",
        "@example/db",
        "--exclude-executor-name",
        "read",
    ]);
    assert_eq!(
        rows(&excluded, "relations", &["line", "relation", "access"]),
        ["4 items read"]
    );
}

#[test]
fn executors_combine_with_sql_tags_without_duplicate_unread_rows() {
    let combined = run_executors(&[
        "src/with-tags.ts",
        "--sql-tag",
        "@example/db#sql",
        "--import-specifier",
        "@example/db",
    ]);
    assert_eq!(
        rows(&combined, "relations", &["line", "relation", "access"]),
        [
            "5 items read",
            "7 orders read",
            "8 ghost_untrusted read",
            "9 accounts read",
        ],
        "{combined:#?}"
    );
    assert_eq!(
        rows(&combined, "unresolved", &["line", "reason"]),
        ["6 dynamic-relation", "8 unread-argument"],
        "{combined:#?}"
    );

    let executors_only = run_executors(&["src/with-tags.ts", "--import-specifier", "@example/db"]);
    assert_eq!(
        rows(
            &executors_only,
            "relations",
            &["line", "relation", "access"]
        ),
        [
            "5 items read",
            "7 orders read",
            "8 ghost_untrusted read",
            "11 accounts read",
        ],
        "{executors_only:#?}"
    );
    assert_eq!(
        rows(&executors_only, "unresolved", &["line", "reason"]),
        [
            "5 unread-argument",
            "6 unread-argument",
            "8 unread-argument",
            "11 unread-argument",
        ],
        "{executors_only:#?}"
    );
}

#[test]
fn namespace_choices_scoped_members_and_handed_builders_cli() {
    let ns = run_executors(&[
        "src/matrix-namespace.ts",
        "--import-specifier",
        "@example/db",
        "--extra-executor-name",
        "runCustom",
    ]);
    assert_eq!(
        rows(&ns, "relations", &["line", "relation", "access"]),
        [
            "5 ns_query_items read",
            "6 ns_read_orders read",
            "7 ns_write_accounts write",
            "9 ns_custom_events read",
            "10 ns_bracket_read_shipments read",
            "15 ns_alias_read_invoices read",
        ],
        "{ns:#?}"
    );
    assert_eq!(
        rows(&ns, "unresolved", &["line", "reason"]),
        [
            "8 unread-argument",
            "11 unread-argument",
            "12 unread-argument",
            "16 unread-argument",
        ],
        "{ns:#?}"
    );

    let ns_replaced = run_executors(&[
        "src/matrix-namespace.ts",
        "--import-specifier",
        "@example/db",
        "--executor-name",
        "runCustom",
    ]);
    assert_eq!(
        rows(&ns_replaced, "relations", &["line", "relation", "access"]),
        ["9 ns_custom_events read"]
    );

    let ns_excluded = run_executors(&[
        "src/matrix-namespace.ts",
        "--import-specifier",
        "@example/db",
        "--exclude-executor-name",
        "read",
    ]);
    assert_eq!(
        rows(&ns_excluded, "relations", &["line", "relation", "access"]),
        ["5 ns_query_items read", "7 ns_write_accounts write"]
    );

    let choices = run_executors(&["src/choices.ts", "--import-specifier", "@example/db"]);
    assert_eq!(
        rows(&choices, "relations", &["line", "relation", "access"]),
        ["24 choice_both read"]
    );
    assert_eq!(
        rows(&choices, "unresolved", &["line", "reason"]),
        [
            "14 unread-argument",
            "15 unread-argument",
            "17 unread-argument",
            "18 unread-argument",
            "19 unread-argument",
            "21 unread-argument",
            "30 unread-argument",
            "31 unread-argument",
            "33 unread-argument",
        ],
        "{choices:#?}"
    );

    let scoped = run_executors(&[
        "src/scoped-members.ts",
        "--import-specifier",
        "@example/db",
        "--extra-executor-name",
        "runCustom",
        "--executor-factory-name",
        "getClient",
        "--executor-type-name",
        "DbClient",
    ]);
    assert_eq!(
        rows(&scoped, "relations", &["line", "relation", "access"]),
        [
            "6 factory_query_items read",
            "7 factory_direct_orders read",
            "17 typed_query_accounts read",
            "18 typed_direct_events read",
        ]
    );
    assert!(rows(&scoped, "unresolved", &["line", "reason"]).is_empty());

    let handed = run_executors(&[
        "src/handed-builder.ts",
        "--sql-tag",
        "@example/db#sql",
        "--import-specifier",
        "@example/db",
    ]);
    assert_eq!(
        rows(&handed, "relations", &["line", "relation", "access"]),
        [
            "5 handed_items read",
            "7 handed_items read",
            "9 aliased_orders read",
            "12 aliased_orders read",
            "14 local_accounts read",
            "18 reused_events read",
            "22 after_shipments read",
            "23 after_shipments read",
            "30 handed_interpolated_orders read",
            "34 handed_where_invoices read",
            "38 handed_wrapped_tickets read",
            "39 handed_wrapped_tickets read",
            "42 plain_bind_customers read",
            "46 local_interpolated_projects read",
        ]
    );
    assert_eq!(
        rows(&handed, "unresolved", &["line", "reason"]),
        [
            "7 unread-argument",
            "12 unread-argument",
            "30 unread-argument",
            "34 unread-argument",
            "39 unread-argument",
        ],
        "{handed:#?}"
    );
}

#[test]
fn merge_default_relations_with_leading_and_enclosing_ctes() {
    let result = report(&["src/merge-default.ts"]);
    assert_eq!(result["unresolved"], serde_json::json!([]));
    assert_eq!(
        rows(&result, "relations", &["relation", "access"]),
        [
            "iris_feed read",
            "iris_bins write",
            "amber_bins write",
            "amber_feed read"
        ]
    );
}
