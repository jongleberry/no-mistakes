use std::path::PathBuf;
use std::process::{Command, Output};

fn fixture_root() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/static-call-properties/fixture"),
    )
}

/// Run inside the fixture with a relative root, as a user at a project root does.
fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(fixture_root())
        .args(["static-call-properties", "--root", "."])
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

/// Human rows, without the parser and OS wording of failure messages.
fn assert_rows(name: &str, args: &[&str]) {
    let mut args = args.to_vec();
    args.extend(["--format", "human"]);
    let text = stdout(&run(&args));
    let stable: Vec<_> = text
        .lines()
        .map(|line| line.split("]: ").next().unwrap())
        .collect();
    insta::with_settings!({ snapshot_path => "common/snapshots", prepend_module_to_snapshot => false }, {
        insta::assert_snapshot!(name, stable.join("\n"));
    });
}

#[test]
fn a_callee_named_alone_matches_the_written_identifier() {
    assert_rows(
        "static_call_properties_written",
        &[
            "src/issue.ts",
            "src/values.ts",
            "src/properties.ts",
            "src/shadowed.ts",
            "src/uncertain.ts",
            "src/ambient.d.ts",
            "src/broken.ts",
            "src/recovered.ts",
            "src/decorator.ts",
            "src/view.tsx",
            "src/unmatched.ts",
            "missing.ts",
            "notes.md",
            "--callee",
            "Setting",
            "--callee",
            "defineNamespace",
            "--property",
            "key",
            "--property",
            "namespace",
        ],
    );
}

#[test]
fn a_callee_with_a_module_matches_what_the_name_is_bound_to() {
    assert_rows(
        "static_call_properties_module",
        &[
            "src/imported.ts",
            "src/created-require.mjs",
            "src/default-import.ts",
            "src/shadowed.ts",
            "src/uncertain.ts",
            "src/unmatched.ts",
            "--callee",
            "Setting=@app/settings",
            "--property",
            "key",
        ],
    );
}

#[test]
fn a_default_export_is_requested_by_the_name_default() {
    assert_rows(
        "static_call_properties_default",
        &[
            "src/default-import.ts",
            "--callee",
            "default=@app/settings",
            "--property",
            "key",
        ],
    );
}

#[test]
fn the_argument_position_selects_the_object() {
    for (position, name) in [
        ("0", "static_call_properties_first_argument"),
        ("1", "static_call_properties_second_argument"),
    ] {
        assert_rows(
            name,
            &[
                "src/arguments.ts",
                "--callee",
                "Setting",
                "--callee",
                "define",
                "--argument",
                position,
                "--property",
                "key",
            ],
        );
    }
}

#[test]
fn json_rows_hold_a_value_or_a_reason() {
    let report: serde_json::Value = serde_json::from_str(&stdout(&run(&[
        "src/issue.ts",
        "--callee",
        "defineNamespace",
        "--property",
        "namespace",
        "--property",
        "key",
        // Repeated input is reported once.
        "--property",
        "key",
        "--json",
    ])))
    .unwrap();

    assert_eq!(
        report,
        serde_json::json!({
            "calls": [
                {
                    "file": "src/issue.ts",
                    "line": 7,
                    "callee": "defineNamespace",
                    "property": "key",
                    "reason": "missing-property",
                },
                {
                    "file": "src/issue.ts",
                    "line": 7,
                    "callee": "defineNamespace",
                    "property": "namespace",
                    "value": "uploads",
                },
            ],
            "partial": false,
            "incompleteFiles": [],
        })
    );
}

#[test]
fn a_module_callee_is_echoed_and_preferred_over_the_written_name() {
    let report: serde_json::Value = serde_json::from_str(&stdout(&run(&[
        "src/created-require.mjs",
        "--callee",
        "Setting",
        "--callee",
        "Setting=@app/settings",
        "--property",
        "key",
        "--json",
    ])))
    .unwrap();

    assert_eq!(report["calls"].as_array().unwrap().len(), 1, "{report:#}");
    assert_eq!(report["calls"][0]["from"], "@app/settings");
    assert_eq!(report["calls"][0]["value"], "created-require");
}

#[test]
fn paths_output_lists_each_file_with_a_call_once() {
    let text = stdout(&run(&[
        "src/issue.ts",
        "src/ambient.d.ts",
        "--callee",
        "Setting",
        "--property",
        "key",
        "--format",
        "paths",
    ]));

    assert_eq!(text, "src/issue.ts\n");
}

#[test]
fn an_invalid_request_is_an_error_before_any_file_is_read() {
    for (callee, property, message) in [
        ("cfg.Setting", "key", "invalid callee"),
        ("1Setting", "key", "invalid callee"),
        ("Setting=", "key", "invalid callee"),
        ("=pkg", "key", "invalid callee"),
        ("Setting", "", "properties must not contain an empty string"),
    ] {
        let output = run(&[
            "missing.ts",
            "--callee",
            callee,
            "--property",
            property,
            "--json",
        ]);

        assert!(!output.status.success(), "{callee:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(message), "{stderr}");
        assert!(!String::from_utf8_lossy(&output.stdout).contains("calls"));
    }
}

#[test]
fn jsx_needs_the_jsx_extension() {
    let text = stdout(&run(&[
        "src/markup.js",
        "src/markup-twin.jsx",
        "--callee",
        "Setting",
        "--property",
        "key",
        "--json",
    ]));
    let report: serde_json::Value = serde_json::from_str(&text).expect("json");

    assert_eq!(report["partial"], true);
    assert_eq!(report["incompleteFiles"][0]["file"], "src/markup.js");
    assert_eq!(report["incompleteFiles"][0]["reason"], "parse-error");
    assert_eq!(report["incompleteFiles"].as_array().unwrap().len(), 1);
    assert_eq!(report["calls"].as_array().unwrap().len(), 1, "{report:#}");
    assert_eq!(report["calls"][0]["file"], "src/markup-twin.jsx");
}

#[test]
fn every_traced_callee_form_is_a_row_and_an_untraced_one_is_not() {
    assert_rows(
        "static_call_properties_forms",
        &[
            "src/indirect.ts",
            "src/reassigned.ts",
            "src/reached.ts",
            "src/other-factory.mjs",
            "src/module-object.mjs",
            "src/untraced.ts",
            "--callee",
            "Setting=@app/settings",
            "--callee",
            "default=@app/settings",
            "--property",
            "key",
        ],
    );
}

#[test]
fn a_namespace_export_named_like_a_function_method_is_a_direct_call() {
    assert_rows(
        "static_call_properties_method_names",
        &[
            "src/method-names.ts",
            "--callee",
            "default=@app/settings",
            "--callee",
            "call=@app/settings",
            "--callee",
            "bind=@app/settings",
            "--callee",
            "apply=@app/settings",
            "--property",
            "key",
        ],
    );
}

#[test]
fn a_type_only_require_is_still_nodes_loader() {
    let files = [
        "argument.ts",
        "const.ts",
        "let.ts",
        "var.ts",
        "function.ts",
        "exported.ts",
        "global-var.ts",
        "global-function.ts",
        "namespace.ts",
        "common.cts",
        "created.mts",
        "types.d.ts",
        "local-const.ts",
        "local-overload.ts",
        "declared-over-local.ts",
    ]
    .map(|file| format!("src/ambient-require/{file}"));
    let mut args: Vec<&str> = files.iter().map(String::as_str).collect();
    args.extend(["--callee", "Setting=@app/settings", "--property", "key"]);
    assert_rows("static_call_properties_ambient_require", &args);
}

#[test]
fn a_nested_declaration_reads_what_the_assignment_reads() {
    assert_rows(
        "static_call_properties_nested",
        &[
            "src/nested.ts",
            "--callee",
            "Setting=@app/settings",
            "--property",
            "key",
        ],
    );
}

/// `cross-assigned.ts` doubles the work with every name if a trace is not kept.
#[test]
fn aliases_that_fill_each_other_are_traced_once() {
    assert_rows(
        "static_call_properties_cycles",
        &[
            "src/cycles.ts",
            "src/cross-assigned.ts",
            "--callee",
            "Setting=@app/settings",
            "--property",
            "key",
        ],
    );
}
