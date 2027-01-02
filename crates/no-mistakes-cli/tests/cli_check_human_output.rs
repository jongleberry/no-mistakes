use std::path::PathBuf;
use std::process::{Command, Output};

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn fixture(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check")
        .join(path)
}

fn test_case(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases")
        .join(path)
}

fn queues_check(root: PathBuf, format: &str, include_diagnostics: bool) -> Output {
    let mut command = bin();
    command
        .args(["--lock-timeout", "0", "queues", "--root"])
        .arg(root)
        .args(["--format", format, "check"]);
    if include_diagnostics {
        command.arg("--include-diagnostics");
    }
    command.output().unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout should be utf8")
}

fn check_human(root: PathBuf) -> Output {
    check_human_with_args(root, &["--config", "config.yml"])
}

fn check_human_with_args(root: PathBuf, extra: &[&str]) -> Output {
    bin()
        .args(["--jobs", "1", "check", "--root"])
        .arg(&root)
        .args(extra)
        .output()
        .unwrap()
}

#[test]
fn check_human_groups_repeated_advisories_after_blocking_findings() {
    let root = fixture("grouped-human-output");
    let output = check_human(root.clone());
    assert_eq!(output.status.code(), Some(1));
    let stdout = stdout(&output);
    assert!(stdout.starts_with("blocking findings (2):\n"));
    assert_eq!(
        stdout
            .matches("live repository scan: `readdirSync` enumerates a relative path")
            .count(),
        2,
        "every blocking finding must remain visible: {stdout}"
    );
    assert_eq!(
        stdout
            .matches("unresolved root: `readdirSync` enumerates a root")
            .count(),
        1,
        "the repeated advisory explanation must be printed once: {stdout}"
    );
    assert!(
        stdout.ends_with("check failed: 2 blocking findings, 12 advisories\n"),
        "summary must be last: {stdout}"
    );
    assert!(stdout.contains(&format!(
        "see all with no-mistakes --jobs 1 check --root {} --config config.yml --format json",
        root.display()
    )));
    let stdout = stdout.replace(root.to_str().unwrap(), "<ROOT>");
    insta::with_settings!({
        snapshot_path => "common/snapshots",
        prepend_module_to_snapshot => false,
        omit_expression => true,
    }, {
        insta::assert_snapshot!("check_human_grouped_advisories", stdout);
    });
}

#[test]
fn check_human_lock_advisory_overflow_points_at_lock_inventory() {
    let root =
        test_case("rules/postgres-lock-written-rows-only/fixture/unresolved-inputs-full-list");
    let selected =
        check_human_with_args(root.clone(), &["--only", "postgres-lock-written-rows-only"]);
    assert!(selected.status.success(), "{selected:?}");
    assert!(
        stdout(&selected).contains("postgres lock-inventory"),
        "{selected:?}"
    );
    let output = check_human_with_args(root.clone(), &[]);

    assert_eq!(output.status.code(), Some(0));
    let stdout = stdout(&output);
    assert!(
        stdout.contains("advisory postgres-lock-written-rows-only (12 occurrences): ")
            && !stdout.contains("application #0"),
        "unresolved lock inputs must collapse into one advisory group without index: {stdout}"
    );
    assert!(
        stdout.contains("and 2 more (see all with no-mistakes --jobs 1 check --root"),
        "the collapsed locations must name the invocation-scoped JSON listing: {stdout}"
    );
    assert!(
        stdout.contains(&format!("--format json; see lock sites in the configured inventory scope, including baselined entries, with `no-mistakes postgres lock-inventory --root {}`", root.display())),
        "the collapsed locations must name the complete listings: {stdout}"
    );
    assert!(
        stdout.ends_with("check passed: 0 blocking findings, 12 advisories\n"),
        "summary must be last: {stdout}"
    );

    let json = check_human_with_args(root.clone(), &["--format", "json"]);
    assert_eq!(json.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    let advisories = report["advisories"].as_array().unwrap();
    let lines = advisories
        .iter()
        .map(|advisory| advisory["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(lines.len(), 12);
    assert!(lines.contains(&28) && lines.contains(&30), "{lines:?}");

    let inventory = bin()
        .args(["postgres", "lock-inventory", "--root"])
        .arg(&root)
        .output()
        .unwrap();
    assert_eq!(inventory.status.code(), Some(0));
    let inventory_report: serde_json::Value = serde_json::from_slice(&inventory.stdout).unwrap();
    assert_eq!(inventory_report["baselineFile"], "lock-baseline.json");
    assert!(inventory_report["added"].as_array().unwrap().is_empty());
    let sites = inventory_report["sites"].as_array().unwrap();
    let site_lines = sites
        .iter()
        .map(|site| site["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(site_lines.len(), 12);
    assert!(
        site_lines.contains(&28) && site_lines.contains(&30),
        "{site_lines:?}"
    );
}

#[test]
fn check_human_lock_inventory_pointer_scopes_the_baselined_claim() {
    let root =
        test_case("rules/postgres-lock-written-rows-only/fixture/unresolved-inputs-full-list");
    let config = root.join("narrow inventory.yml");
    let config = config.to_str().unwrap();
    let output = check_human_with_args(root.clone(), &["--config", config]);
    assert_eq!(output.status.code(), Some(0));
    let stdout = stdout(&output);
    assert!(
        stdout.contains(&format!("see lock sites in the configured inventory scope, including baselined entries, with `no-mistakes postgres lock-inventory --root {} --config '{config}'`", root.display())),
        "the pointer must scope its inventory claim: {stdout}"
    );
    assert!(
        !stdout.contains("all lock sites"),
        "the pointer must not overstate a narrower inventory scope: {stdout}"
    );

    let inventory = bin()
        .args(["postgres", "lock-inventory", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(config)
        .output()
        .unwrap();
    assert_eq!(inventory.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_slice(&inventory.stdout).unwrap();
    assert!(report["sites"].as_array().unwrap().is_empty());
}

#[test]
fn check_human_lock_advisory_overflow_uses_json_without_one_inventory_application() {
    let root =
        test_case("rules/postgres-lock-written-rows-only/fixture/unresolved-inputs-full-list");
    for config_name in ["no-inventory.yml", "multiple-inventory.yml"] {
        let config = root.join(config_name);
        let config = config.to_str().unwrap();
        let output = check_human_with_args(root.clone(), &["--config", config]);
        assert_eq!(output.status.code(), Some(0));
        let stdout = stdout(&output);
        assert!(
            stdout.contains("and 2 more (see all with no-mistakes --jobs 1 check --root"),
            "{config_name} must use the always-runnable JSON listing: {stdout}"
        );
        assert!(
            !stdout.contains("postgres lock-inventory"),
            "{config_name} must not advertise an inventory command that cannot run: {stdout}"
        );

        let json = check_human_with_args(root.clone(), &["--config", config, "--format", "json"]);
        assert_eq!(json.status.code(), Some(0));
        let report: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
        let lines = report["advisories"]
            .as_array()
            .unwrap()
            .iter()
            .map(|advisory| advisory["line"].as_u64().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(lines.len(), 12, "{config_name}: {lines:?}");
        assert!(
            lines.contains(&28) && lines.contains(&30),
            "{config_name}: {lines:?}"
        );
    }
}

#[test]
fn check_human_advisory_only_still_reports_pass() {
    let output = check_human_with_args(fixture("queue-job-state-config/default-on"), &[]);
    assert_eq!(output.status.code(), Some(0));
    let stdout = stdout(&output);
    assert!(stdout.starts_with("advisories (1):\n"));
    assert!(
        stdout.ends_with("check passed: 0 blocking findings, 1 advisory\n"),
        "summary must be last and agree with the exit status: {stdout}"
    );
}

#[test]
fn check_human_groups_advisories_after_redundant_location_prefixes() {
    let root = test_case("rules/postgres-no-test-state-mutation/detached-executors");
    let output = check_human_with_args(root, &["--config", "low.yml", "--format", "human"]);

    assert_eq!(output.status.code(), Some(1));
    let stdout = stdout(&output);
    assert!(
        stdout.contains("advisory postgres-no-test-state-mutation (58 occurrences): ")
            && stdout.matches("legacy-escape.test.ts:4 (bytes ").count() == 2
            && !stdout.contains("application #0"),
        "location prefixes must be removed before grouping without index: {stdout}"
    );
    assert!(
        stdout.contains("tests/after-copy.test.ts:5 unproven SQL at `query` (bytes 192..197)")
            && stdout
                .contains("tests/after-copy.test.ts:6 unproven SQL at `first` (bytes 214..219)"),
        "each preview location must retain its own SQL input: {stdout}"
    );
    assert!(
        stdout.ends_with("check failed: 15 blocking findings, 60 advisories\n"),
        "summary must be last: {stdout}"
    );
}

#[test]
fn check_human_preserves_column_bearing_advisory_locations() {
    let root = test_case("rules/postgres-explain-write-rollback/fixture/cases");
    let config = test_case("rules/postgres-explain-write-rollback/configs/advisory-columns.yml");
    let output = bin()
        .args(["--jobs", "1", "check", "--root"])
        .arg(root)
        .arg("--config")
        .arg(config)
        .args(["--format", "human"])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    let stdout = stdout(&output);
    assert!(
        stdout.contains(
            "advisory postgres-explain-write-rollback benchmarks/unparsed.sql:1:1 cannot verify"
        ),
        "singleton advisories must keep the complete column-bearing location: {stdout}"
    );
    assert!(
        stdout.contains(
            "locations: benchmarks/read-only-and-cte.sql:35:1, benchmarks/read-only-and-cte.sql:36:1, benchmarks/read-only-and-cte.sql:37:1"
        ),
        "grouped advisory locations must keep their columns: {stdout}"
    );
    assert!(
        stdout.contains("(3 occurrences): cannot verify postgres-explain-write-rollback"),
        "the column must not remain in the grouped explanation: {stdout}"
    );
}

#[test]
fn check_human_keeps_baseline_failures_before_advisories() {
    let root = test_case("check-baseline/current");
    let output = bin()
        .args(["--jobs", "1", "check", "--root"])
        .arg(root)
        .args(["--format", "human"])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    let stdout = stdout(&output);
    assert!(
        stdout.starts_with("blocking findings ("),
        "baseline failures must lead the output: {stdout}"
    );
    let baseline = stdout
        .find("New unanalyzable at")
        .or_else(|| stdout.find("Stale "))
        .expect("baseline failure should be visible");
    let advisories = stdout
        .find("advisories (")
        .expect("advisories should be visible");
    assert!(
        baseline < advisories,
        "baseline failures must print before advisories: {stdout}"
    );
    let last = stdout.lines().last().unwrap();
    assert!(
        last.starts_with("check failed: ") && last.ends_with("advisories"),
        "summary must be last: {stdout}"
    );
}

#[test]
fn check_json_still_lists_every_finding() {
    let output = bin()
        .args(["--jobs", "1", "check", "--format", "json", "--root"])
        .arg(fixture("grouped-human-output"))
        .args(["--config", "config.yml"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["rules"].as_array().unwrap().len(), 2);
    assert_eq!(report["advisories"].as_array().unwrap().len(), 12);
}

#[test]
fn queues_check_human_prints_blocking_findings_before_summary() {
    let output = bin()
        .args(["--jobs", "1", "queues", "--root"])
        .arg(fixture("queue-required-config/default-on"))
        .args(["--format", "human", "check"])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    let stdout = stdout(&output);
    assert!(stdout.starts_with("blocking findings (1):\n"));
    assert!(
        stdout.contains("missing-job-option[render]"),
        "blocking finding missing: {stdout}"
    );
    assert!(
        stdout.ends_with("queues check failed: 1 blocking finding, 0 advisories\n"),
        "summary must be last: {stdout}"
    );
}

#[test]
fn queues_check_human_groups_repeated_advisories() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop/job-state-as-record/fixture");
    let output = bin()
        .args(["--jobs", "1", "queues", "--root"])
        .arg(&root)
        .args(["--format", "human", "check"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = stdout(&output);
    assert_eq!(
        stdout
            .matches("queue job state from getJob() guards")
            .count(),
        1,
        "the repeated advisory explanation must be printed once: {stdout}"
    );
    assert!(
        stdout.ends_with("queues check passed: 0 blocking findings, 23 advisories\n"),
        "summary must be last: {stdout}"
    );
    assert!(stdout.contains(&format!(
        "see all with no-mistakes --jobs 1 queues --root {} check --format json",
        root.display()
    )));
    let stdout = stdout.replace(root.to_str().unwrap(), "<ROOT>");
    insta::with_settings!({
        snapshot_path => "common/snapshots",
        prepend_module_to_snapshot => false,
        omit_expression => true,
    }, {
        insta::assert_snapshot!("queues_check_human_grouped_advisories", stdout);
    });
}

#[test]
fn queues_check_human_separates_advisories_and_ends_with_summary() {
    let output = bin()
        .args(["--jobs", "1", "queues", "--root"])
        .arg(fixture("queue-job-state-config/default-on"))
        .args(["--format", "human", "check"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = stdout(&output);
    assert!(
        stdout.ends_with("queues check passed: 0 blocking findings, 1 advisory\n"),
        "summary must be last: {stdout}"
    );
    insta::with_settings!({
        snapshot_path => "common/snapshots",
        prepend_module_to_snapshot => false,
        omit_expression => true,
    }, {
        insta::assert_snapshot!("queues_check_human_advisory_summary", stdout);
    });
}

#[test]
fn check_human_all_skipped_rules_end_with_pass_summary() {
    let output = bin()
        .args(["--lock-timeout", "0", "check", "--root"])
        .arg(test_case("check-selectors/fixture/missing-catalog"))
        .args([
            "--skip",
            "agents-md-max-size",
            "--skip",
            "requires:schemaCatalogPath",
        ])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    let stdout = stdout(&output);
    assert!(stdout.contains("skipped 2 rules"), "{stdout}");
    assert!(
        stdout.ends_with("check passed: 0 blocking findings, 0 advisories\n"),
        "even non-finding output must end with the count summary: {stdout}"
    );
}

#[test]
fn queues_check_non_human_formats_keep_findings_and_diagnostics_complete() {
    let findings_root = fixture("queue-required-config/default-on");
    let diagnostics_root = test_case("queue-ast-hop/unresolved-producer-filter/fixture");

    let json = queues_check(findings_root.clone(), "json", false);
    assert_eq!(json.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(report.as_array().unwrap().len(), 1);
    assert_eq!(report[0]["kind"], "missing-job-option");

    let json_diagnostics = queues_check(diagnostics_root.clone(), "json", true);
    assert_eq!(json_diagnostics.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_slice(&json_diagnostics.stdout).unwrap();
    assert_eq!(report["findings"].as_array().unwrap().len(), 0);
    assert_eq!(report["diagnostics"].as_array().unwrap().len(), 3);

    let yml = queues_check(findings_root.clone(), "yml", false);
    assert_eq!(yml.status.code(), Some(1));
    let yml = stdout(&yml);
    assert!(yml.contains("kind: missing-job-option"), "{yml}");
    assert!(
        yml.contains("message: job options missing attempts"),
        "{yml}"
    );

    let yml_diagnostics = queues_check(diagnostics_root.clone(), "yml", true);
    assert_eq!(yml_diagnostics.status.code(), Some(0));
    let yml = stdout(&yml_diagnostics);
    assert!(yml.contains("diagnostics:"), "{yml}");
    assert!(
        yml.contains("dynamic or unresolved queue producer"),
        "{yml}"
    );

    let markdown = queues_check(findings_root.clone(), "md", false);
    assert_eq!(markdown.status.code(), Some(1));
    let markdown = stdout(&markdown);
    assert!(
        markdown.contains("# Queue check\n- `enqueue.ts`:4 job options missing attempts"),
        "{markdown}"
    );

    let markdown_diagnostics = queues_check(diagnostics_root, "md", true);
    assert_eq!(markdown_diagnostics.status.code(), Some(0));
    let markdown = stdout(&markdown_diagnostics);
    assert!(markdown.contains("## diagnostics"), "{markdown}");
    assert!(
        markdown.contains("- `imported-set.ts`:4 (warning) dynamic or unresolved queue producer"),
        "{markdown}"
    );

    let paths = queues_check(findings_root, "paths", false);
    assert_eq!(paths.status.code(), Some(1));
    assert_eq!(stdout(&paths).trim(), "enqueue.ts:4");
}
