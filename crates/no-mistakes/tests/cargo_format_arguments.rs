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
