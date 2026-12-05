use super::repository_checks::repository_report;

fn cargo_commands(file: &str) -> Vec<Vec<String>> {
    let report = repository_report(&[file]);
    assert!(!report.fallback_triggered, "{file}");
    report
        .checks
        .into_iter()
        .map(|check| check.command)
        .filter(|command| command.first().is_some_and(|program| program == "cargo"))
        .collect()
}

fn mentions(commands: &[Vec<String>], needle: &str) -> bool {
    commands
        .iter()
        .any(|command| command.iter().any(|arg| arg == needle))
}

#[test]
fn repository_rust_source_fixtures_select_the_suite_that_reads_them() {
    for (file, in_crate_suite, in_snapshots) in [
        (
            "test-cases/rules/rust-no-inline-tests/fixture/unit/extra_attrs.rs",
            true,
            true,
        ),
        (
            "test-cases/rules/rust-no-inline-tests/fixture/unit/simple_inline.rs",
            false,
            true,
        ),
        (
            "test-cases/rules/rust-max-lines-per-file/fixture/line-counts/simple.rs",
            true,
            true,
        ),
        (
            "test-cases/rules/rust-max-lines-per-file/fixture/over-src-limit/big.rs",
            false,
            true,
        ),
    ] {
        let commands = cargo_commands(file);
        assert_eq!(
            mentions(&commands, "no-mistakes-rules-quality"),
            in_crate_suite,
            "{file}"
        );
        assert_eq!(
            mentions(&commands, "cli_mrf_snapshot_rust_")
                && mentions(&commands, "suite_cli_postgres"),
            in_snapshots,
            "{file}"
        );
    }
}
