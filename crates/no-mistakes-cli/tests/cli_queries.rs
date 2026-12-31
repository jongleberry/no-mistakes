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

fn json(output: &Output) -> serde_json::Value {
    serde_json::from_str(&stdout(output)).expect("stdout should be json")
}

#[test]
fn importers_reports_direct_importers_and_count() {
    let root = fixture("queries");
    let output = run(&[
        "importers",
        "util.ts",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert!(output.status.success());
    let value = json(&output);
    assert_eq!(value["dependentsCount"], 3);
    assert_eq!(
        value["directImporters"],
        serde_json::json!(["barrel.ts", "broken.ts", "consumer.ts"])
    );
}

#[test]
fn importers_tests_flag_adds_impacted_tests() {
    let root = fixture("queries");
    let output = run(&[
        "importers",
        "util.ts",
        "--root",
        root.to_str().unwrap(),
        "--tests",
        "--json",
    ]);
    assert!(output.status.success());
    assert_eq!(json(&output)["testImpact"]["count"], 1);
}

#[test]
fn exports_of_lists_exports_and_importers() {
    let root = fixture("queries");
    let output = run(&[
        "exports-of",
        "util.ts",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert!(output.status.success());
    assert_eq!(json(&output)["exports"][0]["name"], "used");
}

#[test]
fn exports_of_no_importers_omits_reverse_consumers() {
    let root = fixture("queries");
    let output = run(&[
        "exports-of",
        "util.ts",
        "--root",
        root.to_str().unwrap(),
        "--no-importers",
        "--json",
    ]);

    assert!(output.status.success());
    let exports = json(&output)["exports"].as_array().unwrap().clone();
    assert!(!exports.is_empty());
    assert!(exports
        .iter()
        .all(|export| export["importers"].as_array().unwrap().is_empty()));
}

#[test]
fn dead_exports_exits_non_zero_when_dead() {
    let root = fixture("queries");
    let output = run(&[
        "dead-exports",
        "util.ts",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(json(&output)["anyDead"], true);
}

#[test]
fn dead_exports_rejects_an_unknown_positional_name() {
    let root = fixture("queries");
    let output = run(&[
        "dead-exports",
        "util.ts",
        "removed",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("util.ts exports no `removed`"));
}

#[test]
fn call_sites_reports_argument_shapes() {
    let root = fixture("queries");
    let output = run(&[
        "call-sites",
        "util.ts",
        "used",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert!(output.status.success());
    assert_eq!(json(&output)["callSites"].as_array().unwrap().len(), 4);
}

#[test]
fn resolve_check_exit_codes() {
    let root = fixture("queries");
    let broken = run(&[
        "resolve-check",
        "broken.ts",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(broken.status.code(), Some(1));
    assert_eq!(json(&broken)["allResolve"], false);

    let clean = run(&[
        "resolve-check",
        "consumer.ts",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert!(clean.status.success());
}

#[test]
fn resolve_check_batch_is_deterministic_and_reports_partial_failure() {
    let root = fixture("queries");
    let output = run(&[
        "resolve-check",
        "consumer.ts",
        "broken.ts",
        "consumer.ts",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(1));
    let value = json(&output);
    assert_eq!(value["allResolve"], false);
    assert_eq!(value["unresolvedFiles"], serde_json::json!(["broken.ts"]));
    assert_eq!(
        value["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|result| result["file"].as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["broken.ts", "consumer.ts"]
    );
}

#[test]
fn dependents_of_a_page_include_a_navigation_inside_an_inline_handler() {
    let root = fixture("route-inline-handler");
    let output = run(&[
        "dependents",
        "app/destination/page.tsx",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success());
    insta::assert_snapshot!(
        "dependents_route_inline_handler",
        serde_json::to_string_pretty(&json(&output)).unwrap()
    );
}

#[test]
fn dependents_of_a_page_exclude_a_call_to_a_local_function_named_like_a_helper() {
    let root = fixture("route-shadowed-helper");
    let output = run(&[
        "dependents",
        "app/admin/page.tsx",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success());
    insta::assert_snapshot!(
        "dependents_route_shadowed_helper",
        serde_json::to_string_pretty(&json(&output)).unwrap()
    );
}

#[test]
fn forbidden_dependencies_follow_a_navigation_inside_an_inline_handler() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/forbidden-dependencies/inline-route"),
    );
    let output = run(&[
        "check",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(
        "forbidden_dependencies_inline_route",
        serde_json::to_string_pretty(&json(&output)).unwrap()
    );
}

#[test]
fn human_output_is_readable() {
    let root = fixture("queries");
    let output = run(&[
        "dead-exports",
        "util.ts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "human",
    ]);
    assert!(stdout(&output).contains("dead: DEAD"));
}

#[test]
fn dead_exports_distinguishes_a_rust_typo_from_an_unused_declaration() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/rust-generated-exports/fixture");
    let query = |name| {
        run(&[
            "dead-exports",
            "palette/src/literal.rs",
            name,
            "--root",
            root.to_str().unwrap(),
            "--json",
        ])
    };
    let valid = query("shade");
    assert_eq!(valid.status.code(), Some(1), "{valid:?}");
    assert_eq!(json(&valid)["anyDead"], true);
    let typo = query("shad");
    assert_eq!(typo.status.code(), Some(2), "{typo:?}");
    assert!(String::from_utf8_lossy(&typo.stderr).contains("exports no `shad`"));
}

#[test]
fn dead_exports_keeps_python_assignments_uncertain() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/python-fixture-scope/fixture");
    let query = |name| {
        run(&[
            "dead-exports",
            "ink/other/test_dynamic.py",
            name,
            "--root",
            root.to_str().unwrap(),
            "--json",
        ])
    };
    let constant = query("FIXTURE_NAME");
    assert_eq!(constant.status.code(), Some(0), "{constant:?}");
    assert_eq!(json(&constant)["results"][0]["uncertain"], true);
    assert_eq!(json(&constant)["anyDead"], false);
    let function = query("make_connection");
    // test_broken.py could contain a caller. Its parse failure is part of the answer.
    assert_eq!(function.status.code(), Some(0), "{function:?}");
    let report = json(&function);
    assert_eq!(report["partial"], true);
    assert_eq!(
        report["incompleteFiles"][0]["file"],
        "ink/other/test_broken.py"
    );
    assert_eq!(report["results"][0]["uncertain"], true);
    assert_eq!(report["anyDead"], false);
}

#[test]
fn dead_exports_preserves_unindexed_rust_bindings() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rust-name-resolution");
    let output = run(&[
        "dead-exports",
        "crates/shop/src/native/bindings.rs",
        "Reading",
        "drawer_count",
        "open_port",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let report = json(&output);
    assert_eq!(report["anyDead"], false);
    assert_eq!(report["results"].as_array().unwrap().len(), 3);
    for row in report["results"].as_array().unwrap() {
        assert!(row["uncertain"] == true || row["referenced"] == true);
    }
}

#[test]
fn dead_exports_preserves_macro_generated_methods() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/rust-generated-exports/fixture");
    let query = |file| {
        run(&[
            "dead-exports",
            file,
            "shade",
            "--root",
            root.to_str().unwrap(),
            "--json",
        ])
    };
    let generated = query("palette/src/generated.rs");
    assert_eq!(generated.status.code(), Some(0), "{generated:?}");
    assert_eq!(json(&generated)["results"][0]["uncertain"], true);
    let nested = query("palette/src/nested.rs");
    assert_eq!(nested.status.code(), Some(0), "{nested:?}");
    assert_eq!(json(&nested)["results"][0]["uncertain"], true);
    let literal = query("palette/src/literal.rs");
    assert_eq!(literal.status.code(), Some(1), "{literal:?}");
    assert_eq!(json(&literal)["anyDead"], true);
}

#[test]
fn dead_exports_rejects_typos_in_documented_and_private_use_rust_files() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/rust-dead-exports-scope/fixture");
    let query = |file, name| {
        run(&[
            "dead-exports",
            file,
            name,
            "--root",
            root.to_str().unwrap(),
            "--json",
        ])
    };
    for (file, missing) in [
        ("palette/src/documented.rs", "shad"),
        ("palette/src/plain.rs", "shad"),
        ("palette/src/private_use.rs", "Helper"),
        ("palette/src/private_use.rs", "bild"),
    ] {
        let out = query(file, missing);
        assert_eq!(out.status.code(), Some(2), "{file} {missing}: {out:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr)
                .contains(&format!("{file} exports no `{missing}`")),
            "{out:?}"
        );
    }
    for (file, live) in [
        ("palette/src/documented.rs", "shade"),
        ("palette/src/plain.rs", "shade"),
        ("palette/src/private_use.rs", "build"),
    ] {
        let out = query(file, live);
        assert_eq!(out.status.code(), Some(1), "{file} {live}: {out:?}");
        assert_eq!(json(&out)["anyDead"], true);
    }
    for (file, name) in [
        ("palette/src/pub_use.rs", "Helper"),
        ("palette/src/attr.rs", "shad"),
    ] {
        let out = query(file, name);
        assert_eq!(out.status.code(), Some(0), "{file} {name}: {out:?}");
        assert_eq!(json(&out)["results"][0]["uncertain"], true);
        assert_eq!(json(&out)["anyDead"], false);
    }
}

#[test]
fn dead_exports_keeps_rust_enum_variants_and_trait_items_uncertain() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/rust-dead-exports-scope/fixture");
    let query = |file, names: &[&str]| {
        let mut args = vec!["dead-exports", file];
        args.extend_from_slice(names);
        args.extend_from_slice(&["--root", root.to_str().unwrap(), "--json"]);
        run(&args)
    };
    for (file, member) in [
        ("palette/src/tone.rs", "Warm"),
        ("palette/src/paint.rs", "apply"),
        ("palette/src/paint.rs", "Output"),
        ("palette/src/paint.rs", "KIND"),
    ] {
        let out = query(file, &[member]);
        assert_eq!(out.status.code(), Some(0), "{file} {member}: {out:?}");
        assert_eq!(json(&out)["results"][0]["uncertain"], true);
        assert_eq!(json(&out)["anyDead"], false);
    }
    for (file, item) in [
        ("palette/src/tone.rs", "Tone"),
        ("palette/src/paint.rs", "Paint"),
    ] {
        let out = query(file, &[item]);
        assert_eq!(out.status.code(), Some(1), "{file} {item}: {out:?}");
        assert_eq!(json(&out)["anyDead"], true);
        let listed = query(file, &[]);
        assert_eq!(listed.status.code(), Some(1), "{file}: {listed:?}");
        let names: Vec<_> = json(&listed)["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["name"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(names, vec![item]);
    }
    for missing in ["missing", "Hidden", "internal"] {
        let out = query("palette/src/empty_types.rs", &[missing]);
        assert_eq!(out.status.code(), Some(2), "{missing}: {out:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(&format!(
                "palette/src/empty_types.rs exports no `{missing}`"
            )),
            "{out:?}"
        );
    }
    for item in ["Never", "Marker"] {
        let out = query("palette/src/empty_types.rs", &[item]);
        assert_eq!(out.status.code(), Some(1), "{item}: {out:?}");
        assert_eq!(json(&out)["anyDead"], true);
    }
}

#[test]
fn retained_exports_count_only_other_files() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/retained-exports");
    type Case<'a> = (&'a str, &'a str, &'a str, Option<&'a str>, usize, bool);
    let cases: Vec<Case<'_>> = serde_json::from_str(include_str!(
        "../../../fixtures/retained-exports/cases.json"
    ))
    .unwrap();
    for (project, file, name, reason, count, uncertain) in cases {
        let root = base.join(project);
        let output = run(&[
            "dead-exports",
            file,
            name,
            "--root",
            root.to_str().unwrap(),
            "--json",
        ]);
        let dead = reason.is_none();
        let status = output.status.code();
        assert_eq!(status, Some(i32::from(dead)), "{file} {name}: {output:?}");
        let report = json(&output);
        let row = &report["results"][0];
        assert_eq!(report["anyDead"], dead);
        assert_eq!(row["reason"].as_str(), reason);
        assert_eq!(row["uncertain"].as_bool().unwrap_or(false), uncertain);
        assert_eq!(row["referenced"], count > 0);
        assert_eq!(row["importerCount"], count);
    }
}
include!("cli_queries/generated_sources.rs");
include!("cli_queries/angular_file_replacements.rs");
