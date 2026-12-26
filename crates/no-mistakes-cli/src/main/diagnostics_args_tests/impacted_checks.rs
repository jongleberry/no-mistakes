use clap::Parser;
use no_mistakes::cli_entry::{Cli, Command};

#[test]
fn impacted_checks_parses_environment_and_skip_always_with_defaults() {
    let default = Cli::try_parse_from(["no-mistakes", "impacted-checks", "src/a.ts"]).unwrap();
    assert!(
        matches!(default.command, Command::ImpactedChecks(args) if args.environment == "pre-push" && !args.skip_always)
    );
    let configured = Cli::try_parse_from([
        "no-mistakes",
        "impacted-checks",
        "--environment",
        "pullRequest",
        "--skip-always",
        "src/a.ts",
    ])
    .unwrap();
    assert!(
        matches!(configured.command, Command::ImpactedChecks(args) if args.environment == "pullRequest" && args.skip_always)
    );
}
