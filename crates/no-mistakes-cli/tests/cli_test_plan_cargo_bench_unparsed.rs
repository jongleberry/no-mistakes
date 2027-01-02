// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::cli_test_plan_cargo_benches::{
    bench_fixture, has_bench_skipped, plan_cargo, selected_files,
};

#[test]
fn unparsed_test_readers_keep_bench_files_in_scope() {
    for (fixture, bench, test) in [
        (
            "bench-unparsed-target",
            "targetparse/benches/input.rs",
            "targetparse/tests/smoke.rs",
        ),
        (
            "bench-unparsed-helper",
            "helperparse/benches/input.rs",
            "helperparse/tests/helper_user.rs",
        ),
        (
            "bench-unparsed-inferred-flat",
            "flattest/benches/input.rs",
            "flattest/tests/smoke.rs",
        ),
        (
            "bench-unparsed-inferred-nested",
            "nestedtest/benches/input.rs",
            "nestedtest/tests/smoke.rs",
        ),
        (
            "bench-unparsed-inferred-binary",
            "binparse/benches/input.rs",
            "binparse/tests/smoke.rs",
        ),
        (
            "bench-unparsed-test-mod",
            "modparse/benches/input.rs",
            "modparse/tests/smoke.rs",
        ),
        (
            "bench-unparsed-test-include",
            "includeparse/benches/input.rs",
            "includeparse/tests/smoke.rs",
        ),
        (
            "bench-unparsed-test-include-nested",
            "nestedparse/benches/input.rs",
            "nestedparse/tests/smoke.rs",
        ),
        (
            "bench-unparsed-tested-target-helper",
            "benchhelper/benches/input.rs",
            "benchhelper/tests/smoke.rs",
        ),
        (
            "bench-unparsed-tested-target-helper",
            "examplehelper/benches/input.rs",
            "examplehelper/tests/smoke.rs",
        ),
    ] {
        let root = bench_fixture(fixture);
        let plan = plan_cargo(&root, &["--changed-file", bench]);
        assert!(selected_files(&plan).contains(&test), "{plan}");
        assert!(!has_bench_skipped(&plan, bench), "{plan}");
        assert_eq!(plan["fallback_triggered"], true, "{plan}");
    }
}

#[test]
fn uncompiled_unparsed_fixture_keeps_bench_exclusion() {
    let root = bench_fixture("bench-unparsed-control");
    let file = "app/benches/input.rs";
    let plan = plan_cargo(&root, &["--changed-file", file]);
    assert!(has_bench_skipped(&plan, file), "{plan}");
    assert!(selected_files(&plan).is_empty(), "{plan}");
}

#[test]
fn unparsed_cfg_test_module_under_non_test_bench_keeps_bench_exclusion() {
    let root = bench_fixture("bench-unparsed-bench-test-mod");
    let file = "benchparse/benches/input.rs";
    let plan = plan_cargo(&root, &["--changed-file", file]);
    assert!(has_bench_skipped(&plan, file), "{plan}");
    assert!(selected_files(&plan).is_empty(), "{plan}");
}
