//! Issue #9215: Vitest, Playwright, Swift, and .NET plans warn with
//! `unreadable-source` when an unreadable backend or queue file could connect
//! the change to an unselected test, and stay silent otherwise.
use crate::common::{run, stdout};
use serde_json::Value;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis")
        .join(name)
        .join("fixture")
}

fn plan(framework: &str, root: &Path, extra: &[&str]) -> Value {
    let mut args = vec![
        "tests",
        "plan",
        "--full-suite-threshold=off",
        framework,
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ];
    args.extend_from_slice(extra);
    let output = run(&args);
    assert!(output.status.success(), "{args:?}\n{output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn selected_files(plan: &Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect()
}

fn unreadable_warnings(plan: &Value) -> Vec<&str> {
    let mut files: Vec<_> = plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|warning| warning["type"] == "unreadable-source")
        .map(|warning| warning["file"].as_str().unwrap())
        .collect();
    files.sort_unstable();
    files
}

#[test]
fn vitest_and_playwright_warn_on_unread_go_route_reached_from_go_change() {
    let root = fixture("plan-unread-backend");

    // `go/routes/clean.go` serves a backend HTTP route, so unreadable Python
    // (`python/workers/latin1_worker.py`) can act as a cross-language HTTP intermediary.
    let vitest = plan("vitest", &root, &["--changed-file", "go/money/money.go"]);
    assert_eq!(selected_files(&vitest), ["web/clean.test.ts"], "{vitest}");
    assert_eq!(
        unreadable_warnings(&vitest),
        ["go/routes/latin1.go", "python/workers/latin1_worker.py"],
        "{vitest}"
    );

    let playwright = plan(
        "playwright",
        &root,
        &["--changed-file", "go/money/money.go"],
    );
    assert_eq!(
        selected_files(&playwright),
        ["web/e2e/clean.spec.ts"],
        "{playwright}"
    );
    assert_eq!(
        unreadable_warnings(&playwright),
        ["go/routes/latin1.go", "python/workers/latin1_worker.py"],
        "{playwright}"
    );
}

#[test]
fn vitest_warns_on_unread_python_queue_worker_reached_from_python_change() {
    let root = fixture("plan-unread-backend");
    let vitest = plan("vitest", &root, &["--changed-file", "python/jobs.py"]);
    assert_eq!(
        selected_files(&vitest),
        ["web/queues/clean_producer.test.ts"],
        "{vitest}"
    );
    assert_eq!(
        unreadable_warnings(&vitest),
        ["python/workers/latin1_worker.py"],
        "{vitest}"
    );
}

#[test]
fn swift_and_dotnet_warn_on_unread_go_route_reached_from_go_change() {
    let root = fixture("plan-unread-backend");

    // `go/routes/clean.go` serves a backend HTTP route, so unreadable Python
    // (`python/workers/latin1_worker.py`) can act as a cross-language HTTP intermediary.
    let swift = plan("swift", &root, &["--changed-file", "go/money/money.go"]);
    assert_eq!(
        selected_files(&swift),
        [
            "swift/Tests/ShopClientTests/CleanClientTests.swift",
            "swift/Tests/ShopClientTests/LocalHelperTests.swift",
        ],
        "{swift}"
    );
    assert_eq!(
        unreadable_warnings(&swift),
        ["go/routes/latin1.go", "python/workers/latin1_worker.py"],
        "{swift}"
    );

    let dotnet = plan("dotnet", &root, &["--changed-file", "go/money/money.go"]);
    assert_eq!(
        selected_files(&dotnet),
        [
            "dotnet/ClientTests/CleanClientTests.cs",
            "dotnet/ClientTests/LocalHelperTests.cs",
        ],
        "{dotnet}"
    );
    assert_eq!(
        unreadable_warnings(&dotnet),
        ["go/routes/latin1.go", "python/workers/latin1_worker.py"],
        "{dotnet}"
    );
}

#[test]
fn unrelated_local_edits_emit_no_unreadable_source_warnings() {
    let root = fixture("plan-unread-backend");

    let vitest = plan("vitest", &root, &["--changed-file", "web/button.ts"]);
    assert_eq!(selected_files(&vitest), ["web/button.test.ts"], "{vitest}");
    assert!(unreadable_warnings(&vitest).is_empty(), "{vitest}");

    let playwright = plan("playwright", &root, &["--changed-file", "web/button.ts"]);
    assert_eq!(
        selected_files(&playwright),
        ["web/e2e/about.spec.ts"],
        "{playwright}"
    );
    assert!(unreadable_warnings(&playwright).is_empty(), "{playwright}");

    let swift = plan(
        "swift",
        &root,
        &[
            "--changed-file",
            "swift/Sources/ShopClient/LocalHelper.swift",
        ],
    );
    assert!(unreadable_warnings(&swift).is_empty(), "{swift}");

    let dotnet = plan(
        "dotnet",
        &root,
        &["--changed-file", "dotnet/Client/LocalHelper.cs"],
    );
    assert!(unreadable_warnings(&dotnet).is_empty(), "{dotnet}");
}

#[test]
fn unbridged_repository_emits_no_unreadable_source_warnings() {
    let root = fixture("plan-unread-backend-unbridged");
    let vitest = plan("vitest", &root, &["--changed-file", "go/money/money.go"]);
    assert!(selected_files(&vitest).is_empty(), "{vitest}");
    assert!(unreadable_warnings(&vitest).is_empty(), "{vitest}");
}

#[test]
fn plan_does_not_fail_with_unresolved_config_error() {
    let root = fixture("plan-unread-backend");
    let vitest = plan(
        "vitest",
        &root,
        &[
            "--changed-file",
            "go/money/money.go",
            "--unresolved-config",
            "error",
        ],
    );
    assert_eq!(
        unreadable_warnings(&vitest),
        ["go/routes/latin1.go", "python/workers/latin1_worker.py"],
        "{vitest}"
    );
}

#[test]
fn direct_test_owner_warns_only_for_direct_unreadable_changed_file() {
    let root = fixture("plan-unread-backend");

    let indirect = plan(
        "vitest",
        &root,
        &["--direct-test-owner", "--changed-file", "go/money/money.go"],
    );
    assert!(unreadable_warnings(&indirect).is_empty(), "{indirect}");

    let direct = plan(
        "vitest",
        &root,
        &[
            "--direct-test-owner",
            "--changed-file",
            "go/routes/latin1.go",
        ],
    );
    assert_eq!(
        unreadable_warnings(&direct),
        ["go/routes/latin1.go"],
        "{direct}"
    );
}

#[test]
fn plan_with_no_remaining_tests_emits_no_unreadable_source_warnings() {
    let root = fixture("plan-unread-backend");
    let vitest = plan(
        "vitest",
        &root,
        &[
            "--changed-file",
            "go/money/money.go",
            "--changed-file",
            "web/clean.test.ts",
            "--changed-file",
            "web/latin1.test.ts",
            "--changed-file",
            "web/button.test.ts",
            "--changed-file",
            "web/queues/clean_producer.test.ts",
            "--changed-file",
            "web/queues/latin1_producer.test.ts",
        ],
    );
    assert_eq!(vitest["groups"][1]["remaining"], 0, "{vitest}");
    assert!(unreadable_warnings(&vitest).is_empty(), "{vitest}");
}

#[test]
fn vitest_warns_for_unread_backend_reached_by_process_spawn() {
    let root = fixture("plan-unread-backend-spawn");

    let spawned = plan("vitest", &root, &["--changed-file", "python/helper.py"]);
    assert_eq!(selected_files(&spawned), ["web/run.test.ts"], "{spawned}");
    assert_eq!(
        unreadable_warnings(&spawned),
        ["python/latin1.py"],
        "{spawned}"
    );

    let unrelated = plan("vitest", &root, &["--changed-file", "web/other.ts"]);
    assert_eq!(
        selected_files(&unrelated),
        ["web/other.test.ts"],
        "{unrelated}"
    );
    assert!(unreadable_warnings(&unrelated).is_empty(), "{unrelated}");
}

#[test]
fn vitest_warns_for_unread_worker_reached_through_spawned_queue_producer() {
    let root = fixture("plan-unread-backend-spawn-queue");

    let worker = plan("vitest", &root, &["--changed-file", "go/money/money.go"]);
    assert_eq!(
        selected_files(&worker),
        ["web/run_clean.test.ts"],
        "{worker}"
    );
    assert_eq!(
        unreadable_warnings(&worker),
        ["go/workers/latin1_worker.go"],
        "{worker}"
    );

    let unrelated = plan("vitest", &root, &["--changed-file", "web/other.ts"]);
    assert_eq!(
        selected_files(&unrelated),
        ["web/other.test.ts"],
        "{unrelated}"
    );
    assert!(unreadable_warnings(&unrelated).is_empty(), "{unrelated}");

    let direct = plan(
        "vitest",
        &root,
        &[
            "--direct-test-owner",
            "--changed-file",
            "go/workers/latin1_worker.go",
        ],
    );
    assert_eq!(
        unreadable_warnings(&direct),
        ["go/workers/latin1_worker.go"],
        "{direct}"
    );
}

#[test]
fn vitest_warns_for_unread_http_relay_in_third_language() {
    let root = fixture("plan-unread-backend-relay");
    let relay = plan("vitest", &root, &["--changed-file", "go/ledger/ledger.go"]);
    assert!(selected_files(&relay).is_empty(), "{relay}");
    assert_eq!(
        unreadable_warnings(&relay),
        ["rust/src/gateway.rs"],
        "{relay}"
    );

    for unrelated in ["go/util/local.go", "web/other.ts"] {
        let plan = plan("vitest", &root, &["--changed-file", unrelated]);
        assert!(unreadable_warnings(&plan).is_empty(), "{unrelated}: {plan}");
    }

    let clean_root = fixture("plan-unread-backend-relay-clean");
    let clean = plan(
        "vitest",
        &clean_root,
        &["--changed-file", "go/ledger/ledger.go"],
    );
    assert_eq!(selected_files(&clean), ["web/gateway.test.ts"], "{clean}");
    assert!(unreadable_warnings(&clean).is_empty(), "{clean}");
}

#[test]
fn go_route_warns_about_unread_python_client_with_unselected_tests() {
    let source = fixture("plan-unread-backend");
    let root = crate::saved_fixture::materialize_path(&source);
    let other = source.parent().unwrap().join("other");
    for file in ["go/money/money_test.go", "go/routes/http_test.go"] {
        crate::saved_fixture::copy_file(&other, root.path(), Path::new(file));
    }
    let report = plan("go", root.path(), &["--changed-file", "go/routes/clean.go"]);
    assert_eq!(selected_files(&report), ["go/routes/http_test.go"]);
    assert_eq!(
        unreadable_warnings(&report),
        ["go/routes/latin1.go", "python/workers/latin1_worker.py"]
    );
}
