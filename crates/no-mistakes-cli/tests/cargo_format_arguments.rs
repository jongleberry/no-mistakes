// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{cargo_workspace_fixture, plan_cargo_in, selected_files};

#[test]
fn format_arguments_trace_calls_unless_shadowed() {
    for (fixture, shadowed, reader) in [
        ("format-arguments", false, "tests/render.rs"),
        ("format-disjoint", false, "tests/render.rs"),
        ("format-shadow", true, "tests/render.rs"),
        ("format-inherited", true, "tests/render/child.rs"),
    ] {
        let root = cargo_workspace_fixture().with_file_name(fixture);
        let plan = plan_cargo_in(&root, &["--changed-file", "src/lib.rs"]);
        assert_eq!(plan["fallback_triggered"], shadowed, "{plan:#}");
        let selected = selected_files(&plan);
        assert!(selected.contains(&reader), "{plan:#}");
        insta::assert_snapshot!(fixture, serde_json::to_string_pretty(&plan).unwrap());
    }
}

#[test]
fn macro_use_imports_keep_possible_fixture_readers() {
    for (fixture, imported) in [
        ("format-imported", true),
        ("format-conditional", true),
        ("format-excluded", false),
    ] {
        let root = cargo_workspace_fixture().with_file_name(fixture);
        let plan = plan_cargo_in(&root, &["--changed-file", "fixtures/data.txt"]);
        let selected = selected_files(&plan);
        assert!(selected.contains(&"tests/exact.rs"), "{plan:#}");
        assert_eq!(selected.contains(&"tests/render.rs"), imported, "{plan:#}");
        insta::assert_snapshot!(fixture, serde_json::to_string_pretty(&plan).unwrap());
    }
}

#[test]
fn output_arguments_preserve_reads_and_calls_without_widening() {
    for (fixture, changed, expected) in [
        (
            "output-macros",
            "tests/unrelated.rs",
            vec!["tests/unrelated.rs"],
        ),
        ("output-macros", "src/lib.rs", vec!["tests/output.rs"]),
        ("output-legacy", "src/lib.rs", vec!["tests/output.rs"]),
        (
            "output-macros",
            "fixtures/message.txt",
            vec!["tests/included.rs", "tests/reader.rs"],
        ),
    ] {
        let root = cargo_workspace_fixture().with_file_name(fixture);
        let plan = plan_cargo_in(&root, &["--changed-file", changed]);
        assert_eq!(plan["fallback_triggered"], false, "{fixture}: {plan:#}");
        assert_eq!(selected_files(&plan), expected, "{fixture}: {plan:#}");
    }
}

#[test]
fn uncertain_output_arguments_and_shadowed_names_keep_the_reader() {
    for (fixture, reader) in [
        ("output-local", "tests/output.rs"),
        ("output-alias", "tests/output.rs"),
        ("output-imported", "tests/output.rs"),
        ("output-inherited", "tests/output/child.rs"),
        ("output-env", "tests/output.rs"),
        ("output-nested", "tests/output.rs"),
        ("output-invalid", "tests/output.rs"),
        ("output-qualified", "tests/output.rs"),
    ] {
        let root = cargo_workspace_fixture().with_file_name(fixture);
        let plan = plan_cargo_in(&root, &["--changed-file", "tests/unrelated.rs"]);
        assert_eq!(plan["fallback_triggered"], true, "{fixture}: {plan:#}");
        assert!(
            selected_files(&plan).contains(&reader),
            "{fixture}: {plan:#}"
        );
        assert!(
            plan["fallback_reason"].as_str().unwrap().contains(reader),
            "{fixture}: {plan:#}"
        );
    }
}

#[test]
fn implicit_and_shadowed_calls_keep_the_reader_beside_an_exact_reference() {
    for fixture in [
        "output-absolute",
        "output-dependency",
        "output-dependency-lib",
        "output-writer",
        "output-shared",
        "output-deref",
        "output-display",
        "output-block",
        "output-block-file",
        "output-glob",
        "output-root",
        "output-root-glob",
        "output-include-glob",
        "output-library",
    ] {
        let root = cargo_workspace_fixture().with_file_name(fixture);
        let plan = plan_cargo_in(&root, &["--changed-file", "fixtures/data.txt"]);
        let selected = selected_files(&plan);
        assert!(selected.contains(&"tests/exact.rs"), "{fixture}: {plan:#}");
        assert!(selected.contains(&"tests/render.rs"), "{fixture}: {plan:#}");
    }
}

#[test]
fn cargo_expression_macros_require_a_proven_origin() {
    for (fixture, fallback) in [
        ("module-build", false),
        ("assertion-parent", false),
        ("assertion-shadow", true),
        ("assertion-comparison", true),
        ("assertion-operator", true),
        ("anyhow-operator", true),
        ("anyhow-direct", false),
        ("anyhow-import", false),
        ("anyhow-shadow", true),
        ("anyhow-local", true),
        ("anyhow-alias", true),
        ("anyhow-patch", true),
        ("anyhow-nested", true),
        ("anyhow-invalid", true),
        ("anyhow-condition", true),
    ] {
        let root = cargo_workspace_fixture().with_file_name(fixture);
        let plan = plan_cargo_in(&root, &["--changed-file", "tests/unrelated.rs"]);
        assert_eq!(plan["fallback_triggered"], fallback, "{fixture}: {plan:#}");
        assert_eq!(
            selected_files(&plan).contains(&"tests/check.rs"),
            fallback,
            "{fixture}: {plan:#}"
        );
    }
}

#[test]
fn cargo_expression_macros_trace_argument_dependencies() {
    for fixture in ["anyhow-direct", "anyhow-import"] {
        let root = cargo_workspace_fixture().with_file_name(fixture);
        let plan = plan_cargo_in(&root, &["--changed-file", "src/lib.rs"]);
        assert_eq!(plan["fallback_triggered"], false, "{fixture}: {plan:#}");
        assert_eq!(selected_files(&plan), ["tests/check.rs"], "{plan:#}");
    }
}

#[test]
fn cargo_expression_macros_trace_nested_includes() {
    let root = cargo_workspace_fixture().with_file_name("anyhow-import");
    let plan = plan_cargo_in(&root, &["--changed-file", "fixtures/message.txt"]);
    assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
    assert_eq!(selected_files(&plan), ["tests/check.rs"], "{plan:#}");
}

#[test]
fn cargo_expression_macros_keep_implicit_fixture_readers() {
    for fixture in [
        "assertion-operator",
        "assertion-helper",
        "assertion-deref",
        "anyhow-deref",
    ] {
        let root = cargo_workspace_fixture().with_file_name(fixture);
        let plan = plan_cargo_in(&root, &["--changed-file", "fixtures/value.txt"]);
        assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
        let files = selected_files(&plan);
        assert!(files.contains(&"tests/check.rs"), "{plan:#}");
        assert!(files.contains(&"tests/exact.rs"), "{plan:#}");
    }
}

#[test]
fn bare_feature_predicate_preserves_both_branches_and_inherited_readers() {
    let root = cargo_workspace_fixture().with_file_name("bare-feature");
    for (changed, expected) in [
        ("tests/other.rs", "tests/other.rs"),
        ("src/lib.rs", "tests/gate.rs"),
        ("data", "tests/gate.rs"),
    ] {
        let plan = plan_cargo_in(&root, &["--changed-file", changed]);
        assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
        assert_eq!(selected_files(&plan), [expected], "{plan:#}");
    }

    let inherited = root.with_file_name("inherited-feature");
    let plan = plan_cargo_in(&inherited, &["--changed-file", "data"]);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert!(selected_files(&plan).contains(&"tests/gate.rs"), "{plan:#}");
}
