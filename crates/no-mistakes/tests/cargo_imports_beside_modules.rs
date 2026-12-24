// no-mistakes-disable-file test-correspondence: CLI subprocess exercises the compiled binary
use crate::cargo_unproven_traces::plan;

const FIXTURE: &str = "import-beside-module";
const CLOCK: &str = "app/tests/clock.rs";
const FILES: &str = "app/tests/files.rs";
const PATHS: &str = "app/tests/paths.rs";
const OTHER: &str = "engine/tests/other.rs";

#[test]
fn an_import_keeps_its_users_beside_a_module_of_the_same_name() {
    for (import, module, user) in [
        ("posix", "paths_windows", PATHS),
        // An included file declares the module.
        ("posix_files", "files_windows", FILES),
    ] {
        let (tests, reason) = plan(FIXTURE, &format!("engine/src/{import}.rs"));
        assert_eq!(tests, [user, OTHER], "{import}");
        assert!(reason.is_some(), "{import}");
        // The module decides the path, so its plan stays narrow.
        let (tests, reason) = plan(FIXTURE, &format!("engine/src/{module}.rs"));
        assert_eq!(tests, [user], "{module}");
        assert_eq!(reason, None, "{module}");
    }
}

#[test]
fn a_function_beside_a_module_of_the_same_name_adds_nothing() {
    assert_eq!(
        plan(FIXTURE, "engine/src/clock.rs"),
        (vec![CLOCK.to_string()], None)
    );
    // `lib.rs` holds the imports that the other two go through.
    assert_eq!(plan(FIXTURE, "engine/src/lib.rs").0, [FILES, PATHS, OTHER]);
}
