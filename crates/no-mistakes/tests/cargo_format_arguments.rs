// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{cargo_workspace_fixture, plan_cargo_in, selected_files};

#[test]
fn format_arguments_trace_calls_unless_shadowed() {
    for (fixture, shadowed) in [("format-arguments", false), ("format-shadow", true)] {
        let root = cargo_workspace_fixture().with_file_name(fixture);
        let plan = plan_cargo_in(&root, &["--changed-file", "src/lib.rs"]);
        assert_eq!(plan["fallback_triggered"], shadowed, "{plan:#}");
        let selected = selected_files(&plan);
        assert!(selected.contains(&"tests/render.rs"), "{plan:#}");
        insta::assert_snapshot!(fixture, serde_json::to_string_pretty(&plan).unwrap());
    }
}
