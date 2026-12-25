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
fn users_in(fixture: &str, source: &str) -> Vec<String> {
    let (mut tests, _) = plan(fixture, &format!("engine/src/{source}.rs"));
    tests.retain(|test| test != OTHER);
    tests
}

fn users(source: &str) -> Vec<String> {
    users_in("rivals-beside-module", source)
}

fn glob_users(source: &str) -> Vec<String> {
    users_in("globs-beside-module", source)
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
    // Starting over at each step would multiply them, and three never end.
    assert_eq!(users("clock"), [CLOCK]);
    assert_eq!(users("sleep"), ["app/tests/sleep.rs"]);
    assert_eq!(users("clock/linux"), [""; 0]);
}

#[test]
fn an_import_that_leads_nowhere_on_the_path_links_no_file() {
    assert_eq!(users("timer"), ["app/tests/timer.rs"]);
    assert_eq!(users("api"), [""; 0]);
}

#[test]
fn a_glob_import_keeps_its_users_beside_a_module_that_a_build_can_lack() {
    // `unix.rs` declares the module, and `lib.rs` holds the glob.
    for source in ["unix/paths", "paths_windows"] {
        assert_eq!(users(source), [PATHS], "{source}");
    }
    assert!(users("lib").contains(&PATHS.to_string()));
    // The `cfg` can also stand in the module's own file.
    for source in ["posix/sounds", "sounds"] {
        assert_eq!(glob_users(source), ["app/tests/sounds.rs"], "{source}");
    }
}

#[test]
fn an_included_import_keeps_its_users_beside_a_module() {
    for (import, module, user) in [
        // `included.rs` holds both.
        ("paths_posix", "paths_windows", PATHS),
        // `lib.rs` declares the module.
        ("files_posix", "files_windows", FILES),
        // `included.rs` holds both, and the module is written inline.
        ("clock_posix", "included", CLOCK),
        // The included import is a glob.
        ("posix/timers", "timers_windows", "app/tests/timers.rs"),
    ] {
        for source in [import, module, "included"] {
            let tests = users_in("included-import-beside-module", source);
            assert!(tests.contains(&user.to_string()), "{source}: {tests:?}");
        }
        for source in [import, module] {
            if source != "included" {
                let tests = users_in("included-import-beside-module", source);
                assert_eq!(tests, [user], "{source}");
            }
        }
    }
}

#[test]
fn a_glob_import_can_go_through_a_module_that_another_one_brings_in() {
    for source in ["posix/hub/timers", "timers_windows"] {
        assert_eq!(glob_users(source), ["app/tests/timers.rs"], "{source}");
    }
}

#[test]
fn a_module_that_every_build_has_hides_a_glob_import() {
    assert_eq!(glob_users("colors"), ["app/tests/colors.rs"]);
    assert_eq!(glob_users("defaults/colors"), [""; 0]);
}

#[test]
fn many_glob_imports_of_each_other_are_searched_once() {
    // Twelve modules each bring in every name of the crate. Asking the globs
    // again for each module on the way would multiply at every step.
    for source in ["touchpad/limits", "limits_windows"] {
        assert_eq!(glob_users(source), ["app/tests/limits.rs"], "{source}");
    }
    // Here each of the twelve also has a module of the name.
    for source in ["audio/limits", "touchpad/limits"] {
        let tests = users_in("globs-of-each-other", source);
        assert!(tests.contains(&"app/tests/limits.rs".to_string()), "{source}: {tests:?}");
    }
}

#[test]
fn an_included_glob_needs_no_module_beside_it() {
    let tests = users_in("included-import-beside-module", "posix/volume");
    assert_eq!(tests, ["app/tests/volume.rs"]);
}

#[test]
fn an_included_import_is_followed_through_a_glob() {
    for source in ["sensors/light_posix", "sensors_included", "sensors", "hub"] {
        let tests = users_in("included-import-beside-module", source);
        assert_eq!(tests, ["app/tests/light.rs"], "{source}");
    }
}

#[test]
fn an_included_import_is_followed_by_its_bare_name() {
    let tests = users_in("included-import-beside-module", "storage/disk_posix");
    assert_eq!(tests, ["app/tests/disk.rs"]);
}

#[test]
fn a_test_that_only_a_glob_reaches_leaves_no_other_test_out() {
    const CLI: &str = "app/tests/cli.rs";
    const COLORS: &str = "app/tests/colors.rs";
    const ROWS: &str = "app/tests/rows.rs";
    for (changed, expected) in [
        // `cli.rs` runs the binary of `app`, which uses the engine.
        ("engine/src/unix/paths.rs", vec![CLI, COLORS, PATHS, ROWS, OTHER]),
        ("engine/src/lib.rs", vec![CLI, COLORS, PATHS, ROWS, OTHER]),
        // The same for a glob with no module beside it.
        ("engine/src/palette/colors.rs", vec![CLI, COLORS, PATHS, ROWS, OTHER]),
        // The binary of the file's own package. That a test of `app` names the
        // file proves nothing about it.
        (
            "tool/src/unix/rows.rs",
            vec![ROWS, "tool/tests/cli.rs", "tool/tests/rows.rs"],
        ),
    ] {
        assert_eq!(plan("glob-link-binary", changed).0, expected, "{changed}");
    }
}
