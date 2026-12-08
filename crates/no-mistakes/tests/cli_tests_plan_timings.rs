// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Output};

fn run_tests_plan(root: &Path, args: &[&str], jobs: &str, mode: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    command.args(["tests", "plan"]);
    command.args(args);
    command.args(["--jobs", jobs, "--root"]).arg(root);
    if let Some(mode) = mode {
        command.arg(mode);
    }
    command.output().unwrap()
}

fn parse_timings(stderr: &str) -> BTreeMap<String, (f64, bool)> {
    let mut timings = BTreeMap::new();
    for line in stderr.lines() {
        let Some(rest) = line.strip_prefix("[timing] ") else {
            continue;
        };
        let (label, value) = rest.split_once(": ").expect("timing line separator");
        let (ms_text, parallel) = match value.strip_suffix(" (parallel; non-additive)") {
            Some(trimmed) => (trimmed, true),
            None => (value, false),
        };
        let ms = ms_text
            .strip_suffix("ms")
            .expect("timing line ms unit")
            .parse::<f64>()
            .expect("timing line float");
        assert!(
            timings.insert(label.to_string(), (ms, parallel)).is_none(),
            "duplicate [timing] label `{label}` in:\n{stderr}"
        );
    }
    timings
}

fn assert_no_duplicate_resource_lines(stderr: &str, phase: &str) {
    for prefix in ["[timing]", "[cpu]", "[memory]"] {
        let needle = format!("{prefix} {phase}:");
        let count = stderr.lines().filter(|line| line.starts_with(&needle)).count();
        assert!(count <= 1, "duplicate `{needle}` in:\n{stderr}");
    }
}

fn assert_dispatch_covered(stderr: &str, expected_serial: &[&str], expected_parallel: &[&str]) {
    let timings = parse_timings(stderr);
    let (dispatch_ms, dispatch_parallel) = timings
        .get("invocation.dispatch")
        .copied()
        .expect("invocation.dispatch timing missing");
    assert!(!dispatch_parallel, "invocation.dispatch must be serial:\n{stderr}");

    let mut serial_sum = 0.0;
    for phase in expected_serial {
        assert_no_duplicate_resource_lines(stderr, phase);
        let (ms, parallel) = timings
            .get(*phase)
            .copied()
            .unwrap_or_else(|| panic!("missing `{phase}` in:\n{stderr}"));
        assert!(!parallel, "`{phase}` must be serial:\n{stderr}");
        serial_sum += ms;
    }
    for phase in expected_parallel {
        assert_no_duplicate_resource_lines(stderr, phase);
        let (_, parallel) = timings
            .get(*phase)
            .copied()
            .unwrap_or_else(|| panic!("missing `{phase}` in:\n{stderr}"));
        assert!(parallel, "`{phase}` must be marked parallel:\n{stderr}");
    }

    assert!(
        serial_sum <= dispatch_ms + 1.0,
        "serial tests_plan.* sum ({serial_sum:.3}ms) exceeded invocation.dispatch ({dispatch_ms:.3}ms):\n{stderr}"
    );
    let remainder = dispatch_ms - serial_sum;
    let allowed_remainder = (dispatch_ms * 0.15).max(5.0);
    assert!(
        remainder <= allowed_remainder,
        "unattributed dispatch remainder {remainder:.3}ms > {allowed_remainder:.3}ms (dispatch={dispatch_ms:.3}ms, sum={serial_sum:.3}ms):\n{stderr}"
    );
}

#[cfg(unix)]
fn assert_unix_phase_resources(stderr: &str, expected_serial: &[&str]) {
    for phase in expected_serial {
        let cpu_prefix = format!("[cpu] {phase}: user=");
        let mem_prefix = format!("[memory] {phase}: peak_rss_kib=");
        assert!(
            stderr.lines().any(|line| line.starts_with(&cpu_prefix)),
            "missing `{cpu_prefix}` in:\n{stderr}"
        );
        assert!(
            stderr
                .lines()
                .any(|line| line.starts_with(&mem_prefix) && line.contains(" delta_kib=")),
            "missing `{mem_prefix}` with delta_kib in:\n{stderr}"
        );
    }
    for transparent_or_parallel in ["invocation.dispatch", "read.source"] {
        assert!(
            !stderr
                .lines()
                .any(|line| line.starts_with(&format!("[cpu] {transparent_or_parallel}:"))
                    || line.starts_with(&format!("[memory] {transparent_or_parallel}:"))),
            "unexpected resource line for `{transparent_or_parallel}` in:\n{stderr}"
        );
    }
}

#[test]
fn tests_plan_vitest_verbose_timings_attribute_dispatch_and_resources() {
    let fixture = super::saved_fixture::materialize("performance", "graph-gates");
    let root = fixture.path().canonicalize().unwrap();
    let args = [
        "vitest",
        "--changed-file",
        "packages/core/src/core-0.ts",
        "--format",
        "json",
    ];
    let plain = run_tests_plan(&root, &args, "1", None);
    assert!(
        plain.status.success(),
        "{}",
        String::from_utf8_lossy(&plain.stderr)
    );
    let basic = run_tests_plan(&root, &args, "1", Some("--timings"));
    assert_eq!(basic.status.code(), plain.status.code());
    assert_eq!(basic.stdout, plain.stdout);
    for output in [&plain, &basic] {
        let stderr = String::from_utf8_lossy(&output.stderr);
        for forbidden in ["tests_plan.", "read.source", "[cpu] ", "[memory] "] {
            assert!(
                !stderr.contains(forbidden),
                "unexpected `{forbidden}` without --verbose-timings:\n{stderr}"
            );
        }
    }

    let expected_serial = [
        "tests_plan.inventory",
        "tests_plan.dependencies",
        "tests_plan.resolver",
        "tests_plan.test_projects",
        "tests_plan.discovery",
        "tests_plan.facts",
        "tests_plan.graph_build",
        "tests_plan.fallback",
        "tests_plan.select",
        "tests_plan.assemble",
        "tests_plan.render",
    ];
    for jobs in ["1", "2"] {
        let verbose = run_tests_plan(&root, &args, jobs, Some("--verbose-timings"));
        assert_eq!(verbose.status.code(), plain.status.code());
        assert_eq!(verbose.stdout, plain.stdout);
        let stderr = String::from_utf8_lossy(&verbose.stderr);
        assert_dispatch_covered(&stderr, &expected_serial, &["read.source"]);
        let reads = stderr
            .lines()
            .find_map(|line| line.strip_prefix("[work] source.reads: "))
            .and_then(|value| value.parse::<u64>().ok())
            .expect("[work] source.reads missing");
        assert!(reads > 0, "expected source reads > 0:\n{stderr}");
        #[cfg(unix)]
        assert_unix_phase_resources(&stderr, &expected_serial);
    }
}

#[test]
fn tests_plan_generic_and_direct_owner_verbose_timings_cover_dispatch() {
    let fixture = super::saved_fixture::materialize("performance", "graph-gates");
    let root = fixture.path().canonicalize().unwrap();

    let generic_args = [
        "--changed-file",
        "packages/core/src/core-0.ts",
        "--format",
        "json",
    ];
    let generic_plain = run_tests_plan(&root, &generic_args, "1", None);
    assert!(generic_plain.status.success());
    let generic_verbose = run_tests_plan(&root, &generic_args, "1", Some("--verbose-timings"));
    assert_eq!(generic_verbose.status.code(), generic_plain.status.code());
    assert_eq!(generic_verbose.stdout, generic_plain.stdout);
    let generic_stderr = String::from_utf8_lossy(&generic_verbose.stderr);
    let generic_serial = [
        "tests_plan.inventory",
        "tests_plan.dependencies",
        "tests_plan.resolver",
        "tests_plan.test_projects",
        "tests_plan.discovery",
        "tests_plan.facts",
        "tests_plan.graph_build",
        "tests_plan.fallback",
        "tests_plan.select",
        "tests_plan.assemble",
        "tests_plan.render",
    ];
    assert_dispatch_covered(&generic_stderr, &generic_serial, &["read.source"]);
    #[cfg(unix)]
    assert_unix_phase_resources(&generic_stderr, &generic_serial);

    let direct_args = [
        "vitest",
        "--direct-test-owner",
        "--changed-file",
        "packages/core/src/core-0.ts",
        "--format",
        "json",
    ];
    let direct_plain = run_tests_plan(&root, &direct_args, "2", None);
    assert!(direct_plain.status.success());
    let direct_verbose = run_tests_plan(&root, &direct_args, "2", Some("--verbose-timings"));
    assert_eq!(direct_verbose.status.code(), direct_plain.status.code());
    assert_eq!(direct_verbose.stdout, direct_plain.stdout);
    let direct_stderr = String::from_utf8_lossy(&direct_verbose.stderr);
    let direct_serial = [
        "tests_plan.inventory",
        "tests_plan.dependencies",
        "tests_plan.resolver",
        "tests_plan.test_projects",
        "tests_plan.graph_and_discovery",
        "tests_plan.select",
        "tests_plan.assemble",
        "tests_plan.render",
    ];
    let direct_parallel = [
        "tests_plan.discovery",
        "tests_plan.facts",
        "tests_plan.graph_build",
        "read.source",
    ];
    assert_dispatch_covered(&direct_stderr, &direct_serial, &direct_parallel);
    #[cfg(unix)]
    assert_unix_phase_resources(&direct_stderr, &direct_serial);
}
