use no_mistakes_impacted_checks::{generic_checks, merge_generic_checks, ImpactedChecksReport};
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::config::ci_checks::ChecksConfig;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Deserialize)]
struct RepositoryChecksFile {
    #[serde(default)]
    checks: ChecksConfig,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RustSourceFixtureCase {
    file: String,
    in_crate_suite: bool,
    in_snapshots: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RouteCases {
    empty: Vec<Vec<String>>,
    lockfile: Vec<String>,
    postgres_sql: Vec<String>,
    postgres_engine: Vec<String>,
    quality_metrics: Vec<String>,
    coverage: Vec<String>,
    invocation: Vec<String>,
    rust_source_fixtures: Vec<RustSourceFixtureCase>,
}

fn repo_root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root");
    root.canonicalize().unwrap_or_else(|_| root.to_path_buf())
}

fn route_cases() -> &'static RouteCases {
    static CASES: OnceLock<RouteCases> = OnceLock::new();
    CASES.get_or_init(|| {
        let path = RepoPath::parse("fixtures/impacted-checks/repository-routes.json")
            .unwrap()
            .to_os_path(&repo_root());
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    })
}

fn repository_checks_config() -> &'static ChecksConfig {
    static CONFIG: OnceLock<ChecksConfig> = OnceLock::new();
    CONFIG.get_or_init(|| {
        let path = RepoPath::parse(".no-mistakes.yml")
            .unwrap()
            .to_os_path(&repo_root());
        let parsed: RepositoryChecksFile =
            serde_yaml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        parsed.checks
    })
}

fn repository_report(files: &[&str]) -> ImpactedChecksReport<()> {
    let root = repo_root();
    let changed_files: Vec<String> = files
        .iter()
        .map(|file| (*file).to_string())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let missing: BTreeSet<String> = changed_files
        .iter()
        .filter(|file| {
            !RepoPath::parse(file)
                .map(|path| path.to_os_path(&root).exists())
                .unwrap_or(false)
        })
        .cloned()
        .collect();
    let checks_cfg = repository_checks_config();
    let generic = generic_checks(
        &checks_cfg.commands,
        &changed_files,
        &missing,
        false,
        |file, set| Ok(set.is_match(file)),
    )
    .unwrap();
    let checks = merge_generic_checks(&checks_cfg.commands, Vec::new(), generic);
    ImpactedChecksReport {
        changed_files,
        checks,
        warnings: Vec::new(),
        fallback_triggered: false,
        empty_result: None,
        skills: Vec::new(),
    }
}

fn command_strings(report: &ImpactedChecksReport<()>) -> Vec<String> {
    report.checks.iter().map(|c| c.command.join(" ")).collect()
}

fn cargo_command_strings(file: &str) -> Vec<String> {
    let report = repository_report(&[file]);
    assert!(!report.fallback_triggered, "{file}");
    report
        .checks
        .into_iter()
        .filter(|check| {
            check
                .command
                .first()
                .is_some_and(|program| program == "cargo")
        })
        .map(|check| check.command.join(" "))
        .collect()
}

#[test]
fn repository_quality_configuration_changes_select_their_checks() {
    for (file, expected) in [
        (".jscpd.json", vec!["pnpm run lint:duplicates"]),
        (".oxlintrc.json", vec!["pnpm run lint:js"]),
        (".oxfmtrc.json", vec!["pnpm run fmt:js:check"]),
        ("cspell.config.yaml", vec!["pnpm run lint:spell"]),
        (
            "package.json",
            vec![
                "pnpm run fmt:js:check",
                "pnpm run lint:duplicates",
                "pnpm run lint:js",
                "pnpm run lint:spell",
            ],
        ),
        (
            "pnpm-lock.yaml",
            vec![
                "pnpm run fmt:js:check",
                "pnpm run lint:duplicates",
                "pnpm run lint:js",
                "pnpm run lint:spell",
            ],
        ),
    ] {
        assert_eq!(
            command_strings(&repository_report(&[file])),
            expected,
            "{file}"
        );
    }
}

#[test]
fn repository_docs_select_spelling_with_package_formatting_when_applicable() {
    for (file, expected) in [
        ("docs/cli/impacted-checks.md", vec!["pnpm run lint:spell"]),
        ("README.md", vec!["pnpm run lint:spell"]),
        (
            "packages/no-mistakes/README.md",
            vec!["pnpm run fmt:js:check", "pnpm run lint:spell"],
        ),
    ] {
        assert_eq!(
            command_strings(&repository_report(&[file])),
            expected,
            "{file}"
        );
    }
}

#[test]
fn repository_quality_checks_stay_scoped_and_skip_empty_changes() {
    for files in &route_cases().empty {
        let refs: Vec<&str> = files.iter().map(String::as_str).collect();
        assert!(repository_report(&refs).checks.is_empty(), "{files:?}");
    }
    assert_eq!(
        command_strings(&repository_report(&["crates/no-mistakes/src/cli.rs"])),
        [
            "cargo test --locked -p no-mistakes-core --lib architecture",
            "pnpm run lint:duplicates"
        ]
    );
    assert_eq!(
        command_strings(&repository_report(&[
            "packages/no-mistakes/vendor/generated.js"
        ])),
        ["pnpm run lint:duplicates"]
    );
}

#[test]
fn repository_duplicate_gate_excludes_test_helpers_but_keeps_production_analyzers() {
    for file in [
        "crates/no-mistakes/src/test_support.rs",
        "crates/no-mistakes/src/codebase/dependencies/root_dependency_test_helpers.rs",
        "crates/no-mistakes/src/codebase/ts_resolver/scoped_test_support.rs",
        "crates/no-mistakes/src/codebase/dependencies/graph/test_support/graph_files.rs",
        "crates/no-mistakes-cli/tests/cli.rs",
        "packages/eslint-plugin-no-mistakes/test/helpers.mjs",
    ] {
        assert!(
            !command_strings(&repository_report(&[file]))
                .contains(&"pnpm run lint:duplicates".to_string()),
            "{file}"
        );
    }
    for file in [
        "crates/no-mistakes/src/tests/plan/framework.rs",
        "crates/no-mistakes/src/integration_tests/project_config/parse.rs",
    ] {
        assert_eq!(
            command_strings(&repository_report(&[file])),
            [
                "cargo test --locked -p no-mistakes-core --lib architecture",
                "pnpm run lint:duplicates"
            ],
            "{file}"
        );
    }
}

#[test]
fn repository_deleted_declaration_still_selects_whole_scope_validation() {
    let report = repository_report(&["packages/no-mistakes/deleted.d.ts"]);
    assert_eq!(
        command_strings(&report),
        [
            "pnpm run fmt:js:check",
            "pnpm run lint:duplicates",
            "pnpm run lint:js"
        ]
    );
}

#[test]
fn repository_package_module_variants_and_runner_config_select_lint_and_format() {
    for file in [
        "packages/no-mistakes/scripts/native-package.js",
        "packages/no-mistakes/index.jsx",
        "packages/no-mistakes/test-timeout-policy/index.mjs",
        "packages/no-mistakes/index.d.cts",
        "packages/no-mistakes/index.d.mts",
        "packages/no-mistakes/index.tsx",
    ] {
        assert_eq!(
            command_strings(&repository_report(&[file])),
            [
                "pnpm run fmt:js:check",
                "pnpm run lint:duplicates",
                "pnpm run lint:js"
            ],
            "{file}"
        );
    }
    assert_eq!(
        command_strings(&repository_report(&["vitest.config.js"])),
        ["pnpm run fmt:js:check", "pnpm run lint:js"]
    );
}

#[test]
fn repository_lockfile_changes_select_the_crate_and_native_contract() {
    for file in &route_cases().lockfile {
        let mut expected = vec![
            "cargo test --locked -p no-mistakes-lockfile",
            "node --test crates/no-mistakes-cli/tests/lockfile-contract.cjs",
        ];
        if file.ends_with("npm.rs") {
            expected.push("pnpm run lint:duplicates");
        }
        assert_eq!(
            command_strings(&repository_report(&[file])),
            expected,
            "{file}"
        );
    }
}

#[test]
fn repository_postgres_sql_changes_select_the_crate_and_consumer_contract() {
    for file in &route_cases().postgres_sql {
        assert_eq!(
            cargo_command_strings(file),
            [
                "cargo test --locked -p no-mistakes --test suite_contracts postgres_sql_contract::",
                "cargo test --locked -p no-mistakes-postgres-sql",
            ],
            "{file}"
        );
    }
}

#[test]
fn repository_postgres_engine_changes_select_the_crate_and_consumer_contract() {
    let crate_suite =
        "cargo test --locked -p no-mistakes-postgres-engine --features test-instrumentation";
    let contract =
        "cargo test --locked -p no-mistakes --test suite_contracts postgres_engine_contract::";
    for file in &route_cases().postgres_engine {
        let expected = if file.contains("/fixtures/") {
            vec![crate_suite]
        } else {
            vec![contract, crate_suite]
        };
        assert_eq!(cargo_command_strings(file), expected, "{file}");
    }
}

#[test]
fn repository_quality_metric_changes_select_only_focused_rust_tests() {
    let crate_suite = "cargo test --locked -p no-mistakes-metrics -p no-mistakes-rules-quality";
    let contract =
        "cargo test --locked -p no-mistakes --test suite_contracts quality_rules_contract::";
    for file in &route_cases().quality_metrics {
        let expected = if file.starts_with("fixtures/") {
            vec![crate_suite]
        } else if file.ends_with("quality_rules_contract.rs") {
            vec![contract]
        } else {
            vec![contract, crate_suite]
        };
        assert_eq!(cargo_command_strings(file), expected, "{file}");
    }
}

#[test]
fn repository_coverage_changes_select_the_crate_and_consumer_contract() {
    for file in &route_cases().coverage {
        let mut expected = vec![
            "cargo test --locked -p no-mistakes-coverage",
            "cargo test --locked -p no-mistakes-rules-quality --test coverage_contract",
            "cargo test --locked -p no-mistakes-rules-testing --test coverage_patch_contract",
        ];
        if file.ends_with("invalid_utf8.lcov") {
            expected.insert(
                0,
                "cargo test --locked -p no-mistakes-core --lib codebase::rules::crap",
            );
        }
        assert_eq!(cargo_command_strings(file), expected, "{file}");
    }
}

#[test]
fn repository_invocation_changes_select_the_crate_and_consumer_contract() {
    let crate_suite =
        "cargo test --locked -p no-mistakes-invocation --lib --test windows_job_object";
    let contract =
        "cargo test --locked -p no-mistakes --test suite_contracts invocation_contract::";
    let timeout_cli =
        "cargo test --locked -p no-mistakes --bin no-mistakes invocation::tests::timeout";
    for file in &route_cases().invocation {
        let expected = if file.ends_with("invocation_contract.rs") {
            vec![contract]
        } else if file.contains("not-a-directory") {
            vec![timeout_cli, contract, crate_suite]
        } else {
            vec![contract, crate_suite]
        };
        assert_eq!(cargo_command_strings(file), expected, "{file}");
    }
}

#[test]
fn repository_rust_source_fixtures_select_the_suite_that_reads_them() {
    for case in &route_cases().rust_source_fixtures {
        let cmds = cargo_command_strings(&case.file);
        let has = |needle: &str| cmds.iter().any(|cmd| cmd.contains(needle));
        assert_eq!(
            has("no-mistakes-rules-quality"),
            case.in_crate_suite,
            "{}",
            case.file
        );
        assert_eq!(
            has("cli_mrf_snapshot_rust_") && has("suite_cli_postgres"),
            case.in_snapshots,
            "{}",
            case.file
        );
    }
}

#[test]
fn repository_impacted_checks_changes_select_the_crate_and_consumer_contract() {
    let crate_suite = "cargo test --locked -p no-mistakes-impacted-checks";
    let contract =
        "cargo test --locked -p no-mistakes --test suite_contracts impacted_checks_contract::";
    let arch = "cargo test --locked -p no-mistakes-core --lib architecture";
    for (file, expected) in [
        (
            "crates/no-mistakes-impacted-checks/src/generic.rs",
            vec![contract, crate_suite],
        ),
        (
            "crates/no-mistakes-impacted-checks/Cargo.toml",
            vec![contract, crate_suite],
        ),
        (
            "fixtures/impacted-checks/repository-routes.json",
            vec![crate_suite],
        ),
        (
            "crates/no-mistakes-test-plan/src/impacted_checks/mod.rs",
            vec![
                contract,
                "cargo test --locked -p no-mistakes-core -p no-mistakes --all-features --lib --bins --tests",
                "cargo test --locked -p no-mistakes-napi --lib --features test-instrumentation",
                "cargo test --locked -p no-mistakes-test-plan",
            ],
        ),
        ("crates/no-mistakes/src/lib.rs", vec![arch]),
        (
            "crates/no-mistakes-cli/tests/impacted_checks_contract.rs",
            vec![contract],
        ),
    ] {
        assert_eq!(cargo_command_strings(file), expected, "{file}");
    }
}
