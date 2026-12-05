use super::*;

#[test]
fn check_rule_selectors_default_empty_and_are_repeatable() {
    let default = Cli::try_parse_from(["no-mistakes", "check"]).unwrap();
    assert!(
        matches!(default.command, Command::Check(args) if args.only.is_empty() && args.skip.is_empty())
    );
    let parsed = Cli::try_parse_from([
        "no-mistakes",
        "check",
        "--only",
        "requires:schemaCatalogPath",
        "--only",
        "agents-md-max-size",
        "--skip",
        "postgres-object-naming",
        "--skip",
        "group:postgres",
    ])
    .unwrap();
    assert!(matches!(
        parsed.command,
        Command::Check(args)
            if args.only == ["requires:schemaCatalogPath", "agents-md-max-size"]
                && args.skip == ["postgres-object-naming", "group:postgres"]
    ));
}

#[test]
fn check_accepts_github_format_and_other_commands_reject_it() {
    let cli = Cli::try_parse_from(["no-mistakes", "check", "--format", "github"]).unwrap();
    assert!(matches!(cli.command, Command::Check(_)));
    assert!(Cli::try_parse_from(["no-mistakes", "check", "--format", "github", "--json"]).is_err());
    assert!(Cli::try_parse_from(["no-mistakes", "queues", "--format", "github"]).is_err());
}
