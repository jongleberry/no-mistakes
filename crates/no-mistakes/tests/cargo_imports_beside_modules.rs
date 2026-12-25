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

/// The tests of `app` that a change to `source` of the engine selects.
fn users(source: &str) -> Vec<String> {
    let (mut tests, _) = plan("rivals-beside-module", &format!("engine/src/{source}.rs"));
    tests.retain(|test| test != OTHER);
    tests
}

#[test]
fn each_source_of_a_name_keeps_its_users_when_both_go_through_one_file() {
    for source in ["limits_posix", "limits_windows"] {
        assert_eq!(users(source), ["app/tests/limits.rs"], "{source}");
    }
    // The same for two files of one module.
    for source in ["sizes_posix", "sizes_windows"] {
        assert_eq!(users(source), ["app/tests/sizes.rs"], "{source}");
    }
}

#[test]
fn imports_through_the_module_of_their_own_name_are_followed_once() {
    // They once multiplied at each step, so a plan with three was never ready.
    assert_eq!(users("clock"), [CLOCK]);
    assert_eq!(users("sleep"), ["app/tests/sleep.rs"]);
    assert_eq!(users("clock/linux"), [""; 0]);
}

#[test]
fn an_import_that_leads_nowhere_on_the_path_links_no_file() {
    assert_eq!(users("timer"), ["app/tests/timer.rs"]);
    assert_eq!(users("api"), [""; 0]);
}
