// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};

#[test]
fn vitest_string_roots_follow_the_merged_root_and_literal_working_directory() {
    let root = crate::common::fixture("vitest-string-roots");
    let output = run(&[
        "tests",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "value.ts",
        "--full-suite-threshold=off",
        "--format",
        "paths",
        "--unresolved-config",
        "error",
        "--lock-timeout",
        "0",
    ]);
    assert!(output.status.success(), "{output:?}");
    // Vitest run from each mapped directory discovers these six files.
    assert_eq!(
        stdout(&output).lines().collect::<Vec<_>>(),
        [
            "pkg/[app]/apps/custom/value.unit.ts",
            "pkg/[app]/apps/plain/value.test.ts",
            "pkg/[app]/files/direct/value.unit.ts",
            "pkg/[app]/sub/value.test.ts",
            "pkg/first/apps/a/value.unit.ts",
            "pkg/last/apps/a/value.unit.ts",
        ]
    );
}
