use super::*;
use std::sync::OnceLock;

fn repo_root() -> PathBuf {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
    );
    root.canonicalize().unwrap_or(root)
}

fn repository_config() -> &'static NoMistakesConfig {
    static CONFIG: OnceLock<NoMistakesConfig> = OnceLock::new();
    // Use the real repository configuration: a copied fixture would miss its regression.
    CONFIG.get_or_init(|| crate::config::v2::load_v2_config(&repo_root(), None).unwrap())
}

pub(super) fn repository_report(files: &[&str]) -> ImpactedChecksReport {
    let root = repo_root();
    let changed_files: Vec<String> = files
        .iter()
        .map(|file| (*file).to_string())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let missing: BTreeSet<String> = changed_files
        .iter()
        .filter(|file| !root.join(file).exists())
        .cloned()
        .collect();
    let config = repository_config();
    let generic = generic_checks(config, &changed_files, &missing, false, None).unwrap();
    let checks = merge_generic_checks(config, Vec::new(), generic);
    ImpactedChecksReport {
        changed_files,
        checks,
        warnings: Vec::new(),
        fallback_triggered: false,
        empty_result: None,
    }
}

#[test]
fn repository_declarations_select_lint_and_format_without_file_arguments() {
    let files = [
        "packages/no-mistakes/index.d.ts",
        "packages/no-mistakes/scripts/api.test.js",
        "fixtures/node-api/executed-postgres-sql/public.mts",
    ];
    let mut request = args(&files);
    request.root = repo_root();
    request.generic_only = true;
    let report = generate_impacted_checks(&request).unwrap();
    assert_eq!(
        command_strings(&report),
        command_strings(&repository_report(&files))
    );
    assert_eq!(
        command_strings(&report),
        [
            "pnpm run fmt:js:check",
            "pnpm run lint:duplicates",
            "pnpm run lint:js"
        ]
    );
    assert!(report.warnings.is_empty());
    assert!(!report.fallback_triggered);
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
    for files in [
        vec![],
        vec!["fixtures/node-api/executed-postgres-sql/public.mts"],
        vec!["packages/no-mistakes/node_modules/dependency/index.js"],
        vec!["packages/no-mistakes/coverage/index.html"],
    ] {
        assert!(repository_report(&files).checks.is_empty(), "{files:?}");
    }
    assert_eq!(
        command_strings(&repository_report(&[
            "crates/no-mistakes/src/impacted_checks/mod.rs"
        ])),
        [
            "cargo test --locked -p no-mistakes --lib architecture",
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
        "crates/no-mistakes/src/impacted_checks/tests/repository_checks.rs",
        "crates/no-mistakes/tests/cli.rs",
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
                "cargo test --locked -p no-mistakes --lib architecture",
                "pnpm run lint:duplicates"
            ],
            "{file}"
        );
    }
}

#[test]
fn repository_deleted_declaration_still_selects_whole_scope_validation() {
    // A missing changed path models a deletion; do not create this source file.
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
    // Root runner config is linted and formatted, but outside the crates/packages duplicate scan.
    assert_eq!(
        command_strings(&repository_report(&["vitest.config.js"])),
        ["pnpm run fmt:js:check", "pnpm run lint:js"]
    );
}

#[test]
fn repository_lockfile_changes_select_the_crate_and_native_contract() {
    for file in [
        "crates/no-mistakes-lockfile/src/lockfile/npm.rs",
        "crates/no-mistakes-lockfile/Cargo.toml",
        "fixtures/lockfile/pnpm-parser/sample.yaml",
    ] {
        let mut expected = vec![
            vec!["cargo", "test", "--locked", "-p", "no-mistakes-lockfile"],
            vec![
                "node",
                "--test",
                "crates/no-mistakes/tests/lockfile-contract.cjs",
            ],
        ];
        if file.ends_with("npm.rs") {
            expected.push(vec!["pnpm", "run", "lint:duplicates"]);
        }
        let commands: Vec<_> = repository_report(&[file])
            .checks
            .into_iter()
            .map(|check| check.command)
            .collect();
        assert_eq!(commands, expected, "{file}");
    }
}

#[test]
fn repository_postgres_sql_changes_select_the_crate_and_consumer_contract() {
    for file in [
        "crates/no-mistakes-postgres-sql/src/dml.rs",
        "crates/no-mistakes-postgres-sql/Cargo.toml",
        "fixtures/postgres/function-call-clauses/queries.sql",
        "test-cases/rules/postgres-no-offset/fixture/fail-sql/db/views.sql",
    ] {
        let commands: Vec<_> = repository_report(&[file])
            .checks
            .into_iter()
            .map(|check| check.command)
            .filter(|command| command.first().is_some_and(|program| program == "cargo"))
            .collect();
        assert_eq!(
            commands,
            [
                vec![
                    "cargo",
                    "test",
                    "--locked",
                    "-p",
                    "no-mistakes",
                    "--test",
                    "suite_contracts",
                    "postgres_sql_contract::"
                ],
                vec![
                    "cargo",
                    "test",
                    "--locked",
                    "-p",
                    "no-mistakes-postgres-sql"
                ],
            ],
            "{file}"
        );
    }
}

#[test]
fn repository_postgres_engine_changes_select_the_crate_and_consumer_contract() {
    for file in [
        "crates/no-mistakes-postgres-engine/src/catalog.rs",
        "crates/no-mistakes-postgres-engine/Cargo.toml",
        "crates/no-mistakes/fixtures/postgres-lock-inventory-core/before/locks.sql",
    ] {
        let commands: Vec<_> = repository_report(&[file])
            .checks
            .into_iter()
            .map(|check| check.command)
            .filter(|command| command.first().is_some_and(|program| program == "cargo"))
            .collect();
        let crate_suite = vec![
            "cargo",
            "test",
            "--locked",
            "-p",
            "no-mistakes-postgres-engine",
            "--features",
            "test-instrumentation",
        ];
        let contract = vec![
            "cargo",
            "test",
            "--locked",
            "-p",
            "no-mistakes",
            "--test",
            "suite_contracts",
            "postgres_engine_contract::",
        ];
        let expected = if file.contains("/fixtures/") {
            vec![crate_suite]
        } else {
            vec![contract, crate_suite]
        };
        assert_eq!(commands, expected, "{file}");
    }
}

#[test]
fn repository_quality_metric_changes_select_only_focused_rust_tests() {
    let crate_suite = vec![
        "cargo",
        "test",
        "--locked",
        "-p",
        "no-mistakes-metrics",
        "-p",
        "no-mistakes-rules-quality",
    ];
    let contract = vec![
        "cargo",
        "test",
        "--locked",
        "-p",
        "no-mistakes",
        "--test",
        "suite_contracts",
        "quality_rules_contract::",
    ];
    for file in [
        "crates/no-mistakes-metrics/src/ts.rs",
        "crates/no-mistakes-rules-quality/Cargo.toml",
        "crates/no-mistakes-metrics/tests/snapshots/complexity_fixtures__rust_decision_points.snap",
        "fixtures/metrics/complexity/rust_decision_points.rs",
        "crates/no-mistakes-rules-quality/src/crap.rs",
        "fixtures/metrics/crap/first.lcov",
        "fixtures/metrics/duplication/send.ts",
        "crates/no-mistakes-metrics/src/duplication.rs",
        "crates/no-mistakes/tests/quality_rules_contract.rs",
    ] {
        let report = repository_report(&[file]);
        assert!(!report.fallback_triggered, "{file}");
        let commands: Vec<_> = report
            .checks
            .into_iter()
            .map(|check| check.command)
            .filter(|command| command.first().is_some_and(|program| program == "cargo"))
            .collect();
        let expected = if file.starts_with("fixtures/metrics/") {
            vec![crate_suite.clone()]
        } else if file.ends_with("quality_rules_contract.rs") {
            vec![contract.clone()]
        } else {
            vec![contract.clone(), crate_suite.clone()]
        };
        assert_eq!(commands, expected, "{file}");
    }
}

#[test]
fn repository_coverage_changes_select_the_crate_and_consumer_contract() {
    for file in [
        "crates/no-mistakes-coverage/src/parse.rs",
        "crates/no-mistakes-coverage/Cargo.toml",
        "crates/no-mistakes-coverage/tests/snapshots/lcov_parse_edge_cases__standard_records.snap",
        "fixtures/coverage/standard_records.lcov",
        "fixtures/coverage/invalid_utf8.lcov",
    ] {
        let report = repository_report(&[file]);
        assert!(!report.fallback_triggered, "{file}");
        let commands: Vec<_> = report
            .checks
            .into_iter()
            .map(|check| check.command)
            .filter(|command| command.first().is_some_and(|program| program == "cargo"))
            .collect();
        let mut expected = vec![
            vec!["cargo", "test", "--locked", "-p", "no-mistakes-coverage"],
            vec![
                "cargo",
                "test",
                "--locked",
                "-p",
                "no-mistakes-rules-quality",
                "--test",
                "coverage_contract",
            ],
        ];
        if file == "fixtures/coverage/invalid_utf8.lcov" {
            expected.insert(
                0,
                vec![
                    "cargo",
                    "test",
                    "--locked",
                    "-p",
                    "no-mistakes",
                    "--lib",
                    "codebase::rules::crap",
                ],
            );
        }
        assert_eq!(commands, expected, "{file}");
    }
}

#[test]
fn repository_invocation_changes_select_the_crate_and_consumer_contract() {
    let crate_suite = vec![
        "cargo",
        "test",
        "--locked",
        "-p",
        "no-mistakes-invocation",
        "--lib",
        "--test",
        "windows_job_object",
    ];
    let contract = vec![
        "cargo",
        "test",
        "--locked",
        "-p",
        "no-mistakes",
        "--test",
        "suite_contracts",
        "invocation_contract::",
    ];
    let timeout_cli = vec![
        "cargo",
        "test",
        "--locked",
        "-p",
        "no-mistakes",
        "--bin",
        "no-mistakes",
        "invocation::tests::timeout",
    ];
    for file in [
        "crates/no-mistakes-invocation/src/invocation/lock.rs",
        "crates/no-mistakes-invocation/Cargo.toml",
        "fixtures/invocation/deadline-json/unicode.json",
        "fixtures/invocation/not-a-directory/not-a-directory",
        "crates/no-mistakes/tests/invocation_contract.rs",
    ] {
        let report = repository_report(&[file]);
        assert!(!report.fallback_triggered, "{file}");
        let commands: Vec<_> = report
            .checks
            .into_iter()
            .map(|check| check.command)
            .filter(|command| command.first().is_some_and(|program| program == "cargo"))
            .collect();
        let expected = if file.ends_with("invocation_contract.rs") {
            vec![contract.clone()]
        } else if file.contains("not-a-directory") {
            vec![timeout_cli.clone(), contract.clone(), crate_suite.clone()]
        } else {
            vec![contract.clone(), crate_suite.clone()]
        };
        assert_eq!(commands, expected, "{file}");
    }
}
