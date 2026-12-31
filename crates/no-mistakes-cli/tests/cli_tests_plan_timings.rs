// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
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

fn assert_dispatch_phases(stderr: &str, expected_serial: &[&str], expected_parallel: &[&str]) {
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
    // Dispatch includes scheduling delays between phases. Count graph builds directly.
    assert_eq!(
        stderr
            .lines()
            .find_map(|line| line.strip_prefix("[work] graph.builds: ")),
        Some("1"),
        "expected one graph build:\n{stderr}"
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
fn dispatch_attribution_accepts_time_between_phases() {
    let stderr = include_str!("../../../fixtures/performance/tests-plan-timings/dispatch-gap.txt");
    assert_dispatch_phases(
        stderr,
        &["tests_plan.graph_build", "tests_plan.render"],
        &["read.source"],
    );
}

#[test]
fn tests_plan_vitest_verbose_timings_report_phases_resources_and_one_graph_build() {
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
        assert_dispatch_phases(&stderr, &expected_serial, &["read.source"]);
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
fn tests_plan_generic_and_direct_owner_verbose_timings_report_phases_resources_and_one_graph_build() {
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
    assert_dispatch_phases(&generic_stderr, &generic_serial, &["read.source"]);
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
    assert_dispatch_phases(&direct_stderr, &direct_serial, &direct_parallel);
    #[cfg(unix)]
    assert_unix_phase_resources(&direct_stderr, &direct_serial);
}

fn git_cmd(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

#[test]
fn tests_plan_changes_late_lockfile_graph_stays_top_level_serial() {
    let union_source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/tests-plan-changes-union");
    let repo = super::saved_fixture::materialize_path(&union_source.join("base"));
    git_cmd(repo.path(), &["init", "-b", "main"]);
    git_cmd(
        repo.path(),
        &["config", "user.email", "test@example.invalid"],
    );
    git_cmd(repo.path(), &["config", "user.name", "Test"]);
    git_cmd(repo.path(), &["add", "."]);
    git_cmd(repo.path(), &["commit", "-m", "base"]);
    let base_sha = git_cmd(repo.path(), &["rev-parse", "HEAD"]);
    std::fs::copy(
        union_source.join("patches/untraceable-pnpm-lock.yaml"),
        repo.path().join("pnpm-lock.yaml"),
    )
    .unwrap();
    git_cmd(repo.path(), &["add", "."]);
    git_cmd(repo.path(), &["commit", "-m", "head"]);

    let report_path = union_source.join("reports/lockfile-only.json");
    let report_arg = report_path.to_str().unwrap();
    let args = [
        "vitest",
        "--base",
        &base_sha,
        "--changes",
        report_arg,
        "--environment",
        "review",
        "--limit-files",
        "1",
        "--format",
        "json",
    ];
    let output = run_tests_plan(repo.path(), &args, "1", Some("--verbose-timings"));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    let expected_serial = [
        "tests_plan.inventory",
        "tests_plan.dependencies",
        "tests_plan.resolver",
        "tests_plan.test_projects",
        "tests_plan.fallback",
        "tests_plan.discovery",
        "tests_plan.select",
        "tests_plan.facts",
        "tests_plan.graph_build",
        "tests_plan.assemble",
        "tests_plan.render",
    ];
    assert_dispatch_phases(&stderr, &expected_serial, &["read.source"]);
    #[cfg(unix)]
    assert_unix_phase_resources(&stderr, &expected_serial);

    let changes_root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/tests-plan-changes");
    let generic = run_tests_plan(
        &changes_root,
        &["--changes", "reports/matched.json", "--format", "json"],
        "1",
        Some("--verbose-timings"),
    );
    assert!(generic.status.success());
    let generic_stderr = String::from_utf8_lossy(&generic.stderr);
    assert_dispatch_phases(
        &generic_stderr,
        &[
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
        ],
        &["read.source"],
    );
}

#[test]
fn generic_plan_skips_fixture_writes_without_playwright_projects() {
    let fixture = super::saved_fixture::materialize("performance", "vitest-only-writes");
    let output = run_tests_plan(
        fixture.path(),
        &[
            "--changed-file",
            "options.ts",
            "--full-suite-threshold=off",
            "--json",
        ],
        "1",
        Some("--verbose-timings"),
    );
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["selected_tests"][0]["test_file"], "unit.spec.ts");
    let stderr = String::from_utf8(output.stderr).unwrap();
    // Neither the support modules nor the Vitest spec need Playwright semantics.
    assert!(stderr.contains("[work] graph.builds: 1"), "{stderr}");
    assert!(
        !stderr.contains("[work] ts_facts.prepared_semantic_builds:"),
        "{stderr}"
    );
}

#[test]
fn generic_plan_keeps_side_effect_writer_through_barrel_alias_and_fixture_chain() {
    let fixture = super::saved_fixture::materialize("performance", "playwright-support-writes");
    let output = run_tests_plan(
        fixture.path(),
        &[
            "--changed-file",
            "app/cart/tools/page.tsx",
            "--full-suite-threshold=off",
            "--json",
        ],
        "1",
        None,
    );
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["fallback_triggered"], false);
    let selected = &report["selected_tests"][0];
    assert_eq!(selected["test_file"], "specs/tools.spec.ts");
    assert_eq!(selected["reasons"][0]["via"][0], "route");
}

#[test]
fn configless_playwright_spec_links_suite_base_without_use_warnings() {
    let fixture = super::saved_fixture::materialize("performance", "playwright-fallback-suite");
    let output = run_tests_plan(
        fixture.path(),
        &[
            "playwright",
            "--changed-file",
            "app/admin/settings/page.tsx",
            "--full-suite-threshold=off",
            "--json",
        ],
        "1",
        None,
    );
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["fallback_triggered"], false);
    let selected = &report["selected_tests"][0];
    assert_eq!(selected["test_file"], "specs/settings.spec.ts", "{report}");
    assert_eq!(selected["reasons"][0]["via"][0], "route");
    assert_eq!(report["warnings"], serde_json::json!([]));
}

#[test]
fn generic_plan_keeps_vitest_selector_edges_without_playwright_projects() {
    let fixture = super::saved_fixture::materialize("performance", "vitest-selector");
    let output = run_tests_plan(
        fixture.path(),
        &[
            "--changed-file",
            "ui/Save.tsx",
            "--full-suite-threshold=off",
            "--json",
        ],
        "1",
        None,
    );
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let selected = &report["selected_tests"][0];
    assert_eq!(selected["test_file"], "unit.spec.ts", "{report}");
    assert_eq!(selected["reasons"][0]["via"][0], "selector");
}
