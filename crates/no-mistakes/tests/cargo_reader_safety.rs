// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{cargo_workspace_fixture, plan_cargo_in, selected_files};

#[test]
fn opaque_includes_cannot_hide_behind_an_exact_reader() {
    let root = cargo_workspace_fixture().with_file_name("opaque");
    let plan = plan_cargo_in(&root, &["--changed-file", "fixtures/data.txt"]);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(
        selected_files(&plan),
        ["tests/bytes.rs", "tests/exact.rs", "tests/text.rs"]
    );
}

#[test]
fn changing_a_path_constructor_reaches_literal_and_computed_joins() {
    let root = cargo_workspace_fixture().with_file_name("constructors");
    let plan = plan_cargo_in(&root, &["--changed-file", "tests/helpers/mod.rs"]);
    assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
    for file in ["tests/plain.rs", "tests/literal.rs", "tests/computed.rs"] {
        assert!(selected_files(&plan).contains(&file), "{plan:#}");
    }
}
