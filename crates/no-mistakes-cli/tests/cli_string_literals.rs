use std::path::PathBuf;
use std::process::{Command, Output};

fn fixture_root() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/string-literals/fixture"),
    )
}

/// Run inside the fixture with a relative root, as a user at a project root does.
fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(fixture_root())
        .args(["string-literals", "--root", "."])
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

const FILES: [&str; 20] = [
    "src/ambient.d.ts",
    "src/broken.ts",
    "src/comments.ts",
    "src/directives.jsx",
    "src/escapes.ts",
    "src/included.tsx",
    "src/loader-assigned.js",
    "src/loader-cast.ts",
    "src/loader-default.mjs",
    "src/loader-imported.mjs",
    "src/loader-local.ts",
    "src/loader-module-object.mjs",
    "src/rebound-require.js",
    "src/required.cts",
    "src/specifiers.mts",
    "src/type-only.ts",
    "src/unnamed-positions.ts",
    "notes.md",
    "missing.ts",
    // Repeated input is read once.
    "src/comments.ts",
];

#[test]
fn every_position_reports_or_omits_its_value() {
    let mut args = FILES.to_vec();
    args.extend(["--format", "human"]);
    let text = stdout(&run(&args));
    // Failure messages carry parser and OS wording; keep only the file and reason.
    let stable: Vec<_> = text
        .lines()
        .map(|line| line.split("]: ").next().unwrap())
        .collect();

    insta::with_settings!({ snapshot_path => "common/snapshots", prepend_module_to_snapshot => false }, {
        insta::assert_snapshot!("string_literals_human", stable.join("\n"));
    });
}

#[test]
fn json_rows_carry_file_line_and_value_and_every_gap() {
    let args = [
        "src/broken.ts",
        "src/loader-local.ts",
        "missing.ts",
        "--json",
    ];
    let report: serde_json::Value = serde_json::from_str(&stdout(&run(&args))).unwrap();

    // `broken.ts` fails past recovery, so every row is from the file that parses.
    let row = |line: u32, value: &str| serde_json::json!({ "file": "src/loader-local.ts", "line": line, "value": value });
    assert_eq!(
        report["literals"],
        serde_json::json!([row(3, "registry.name"), row(4, "registry.lookup")])
    );
    assert_eq!(report["partial"], true);
    let gaps = report["incompleteFiles"].as_array().unwrap();
    assert_eq!(gaps[0]["file"], "missing.ts");
    assert_eq!(gaps[0]["reason"], "operational-error");
    assert_eq!(gaps[1]["file"], "src/broken.ts");
    assert_eq!(gaps[1]["reason"], "parse-error");
    assert!(gaps
        .iter()
        .all(|gap| !gap["message"].as_str().unwrap().is_empty()));
}

#[test]
fn prefixes_match_the_start_of_the_whole_value() {
    let files = ["src/comments.ts", "src/included.tsx", "--json"];
    let mut args = files.to_vec();
    args.extend(["--prefix", "nav.", "--prefix", "settings."]);
    let report: serde_json::Value = serde_json::from_str(&stdout(&run(&args))).unwrap();

    let values: Vec<_> = report["literals"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["line"].as_u64().unwrap(),
                row["value"].as_str().unwrap(),
            )
        })
        .collect();
    // The sentence in comments.ts mentions `nav.home` but does not start with it.
    assert_eq!(
        values,
        [
            (3, "nav.home"),
            (3, "nav.about"),
            (3, "nav.help"),
            (4, "nav.home"),
            (7, "settings.title"),
            (8, "settings.body"),
            (25, "nav.home"),
        ]
    );
}

/// The shape the asking project uses for its message keys.
const KEY_SHAPE: &str = r"(?:common|nav|settings)\.(?:[A-Za-z0-9_]+\.)*[A-Za-z0-9_]+";

fn values(args: &[&str]) -> Vec<(String, u64, String)> {
    let report: serde_json::Value = serde_json::from_str(&stdout(&run(args))).unwrap();
    report["literals"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let text = |key: &str| row[key].as_str().unwrap().to_string();
            (text("file"), row["line"].as_u64().unwrap(), text("value"))
        })
        .collect()
}

#[test]
fn a_pattern_must_match_the_whole_value() {
    let rows = values(&[
        "src/comments.ts",
        "src/included.tsx",
        "--pattern",
        KEY_SHAPE,
        "--json",
    ]);
    let lines: Vec<_> = rows.iter().map(|row| (row.1, row.2.as_str())).collect();

    // Neither the comment, the sentence nor `common.nav & AB …` is the whole shape.
    assert_eq!(
        lines,
        [
            (3, "nav.home"),
            (3, "nav.about"),
            (3, "nav.help"),
            // `'nav.home' as const`
            (4, "nav.home"),
            (7, "settings.title"),
            (8, "settings.body"),
            (11, "common.menu"),
            (12, "common.id"),
            (16, "common.fallback"),
            (23, "common.page"),
            (25, "nav.home"),
        ]
    );
}

#[test]
fn a_pattern_and_prefixes_both_apply() {
    let rows = values(&[
        "src/included.tsx",
        "--pattern",
        KEY_SHAPE,
        "--prefix",
        "settings.",
        "--json",
    ]);

    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.2.starts_with("settings.")));
}

#[test]
fn an_invalid_pattern_is_an_error_before_any_file_is_read() {
    // The last one is valid only once wrapped, and would escape the anchors.
    for pattern in ["(", "", "  ", "a)|(b"] {
        let output = run(&["missing.ts", "--pattern", pattern, "--json"]);

        assert!(!output.status.success(), "{pattern:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("invalid pattern"), "{stderr}");
        assert!(!String::from_utf8_lossy(&output.stdout).contains("literals"));
    }
}

#[test]
fn an_empty_prefix_is_an_error_before_any_file_is_read() {
    let output = run(&["missing.ts", "--prefix", "", "--json"]);

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("prefixes must not contain an empty string"),
        "{stderr}"
    );
    assert!(!String::from_utf8_lossy(&output.stdout).contains("literals"));
}

#[test]
fn paths_output_lists_each_file_with_a_value_once() {
    let text = stdout(&run(&[
        "src/escapes.ts",
        "src/ambient.d.ts",
        "--format",
        "paths",
    ]));

    assert_eq!(text, "src/escapes.ts\n");
}

#[test]
fn jsx_in_js_gives_the_literals_of_its_jsx_twin() {
    let text = stdout(&run(&["src/markup.js", "src/markup-twin.jsx", "--json"]));
    let report: serde_json::Value = serde_json::from_str(&text).expect("json");

    assert_eq!(report["partial"], false, "{report:#}");
    let values = |file: &str| -> Vec<serde_json::Value> {
        let literals = report["literals"].as_array().unwrap().iter();
        literals
            .filter(|literal| literal["file"] == file)
            .map(|literal| literal["value"].clone())
            .collect()
    };
    assert_eq!(values("src/markup.js"), ["nav.home", "nav.setting"]);
    assert_eq!(values("src/markup-twin.jsx"), values("src/markup.js"));
}

#[test]
fn source_policy_paths_warn_for_automatic_skips_only() {
    let root = fixture_root().join("../../source-policy/fixture");
    for args in [
        &["string-literals"][..],
        &["sql-relations", "--import-specifier", "@example/db"],
        &[
            "static-call-properties",
            "--callee",
            "helper",
            "--property",
            "key",
        ],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .current_dir(&root)
            .args(args)
            .args(["large.ts", "vendor/listed.ts", "--format", "paths"])
            .output()
            .unwrap();
        let expected = if args[0] == "sql-relations" {
            "large.ts\nvendor/listed.ts\n"
        } else {
            ""
        };
        assert_eq!(stdout(&output), expected);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("large.ts: exceeds filesystem.maxFileSize"),
            "{stderr}"
        );
        assert!(!stderr.contains("listed.ts"));
    }
}

#[test]
fn source_policy_graph_queries_report_the_omitted_source() {
    let root = fixture_root().join("../../source-policy/fixture");
    for args in [
        &["effects", "service", "--entry", "large.ts"][..],
        &["rsc-callers", "helper.ts"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .current_dir(&root)
            .args(args)
            .args(["--format", "json"])
            .output()
            .unwrap();
        let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(report["partial"], true);
        assert!(report["incompleteFiles"]
            .as_array()
            .unwrap()
            .iter()
            .any(|gap| gap["file"] == "large.ts"));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("large.ts: exceeds filesystem.maxFileSize"));
        assert!(!stderr.contains("listed.ts"));
    }
}
