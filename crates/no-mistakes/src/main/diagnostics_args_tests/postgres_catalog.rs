use super::{Cli, Command, Parser};

#[test]
fn check_catalog_options_validate_values() {
    use no_mistakes::check_runner::{CatalogConflictTreatment, CatalogConflicts};
    let default = Cli::try_parse_from(["no-mistakes", "check"]).unwrap();
    assert!(
        matches!(default.command, Command::Check(args) if args.connection_env.is_none() && args.catalog_conflicts.is_none() && args.catalog_conflict_treatment.is_none())
    );
    let parsed = Cli::try_parse_from([
        "no-mistakes",
        "check",
        "--connection-env",
        "DATABASE_URL",
        "--catalog-conflicts",
        "error",
        "--catalog-conflict-treatment",
        "database",
    ])
    .unwrap();
    assert!(
        matches!(parsed.command, Command::Check(args) if args.connection_env.as_deref() == Some("DATABASE_URL") && args.catalog_conflicts == Some(CatalogConflicts::Error) && args.catalog_conflict_treatment == Some(CatalogConflictTreatment::Database))
    );
    assert!(Cli::try_parse_from(["no-mistakes", "check", "--catalog-conflicts", "bad"]).is_err());
    assert!(Cli::try_parse_from([
        "no-mistakes",
        "check",
        "--catalog-conflict-treatment",
        "bad"
    ])
    .is_err());
}

#[test]
fn check_effort_is_optional_and_accepts_only_implemented_levels() {
    use no_mistakes::config::v2::Effort;
    let default = Cli::try_parse_from(["no-mistakes", "check"]).unwrap();
    assert!(matches!(default.command, Command::Check(args) if args.effort.is_none()));
    for (value, expected) in [("low", Effort::Low), ("max", Effort::Max)] {
        let parsed = Cli::try_parse_from(["no-mistakes", "check", "--effort", value]).unwrap();
        assert!(matches!(parsed.command, Command::Check(args) if args.effort == Some(expected)));
    }
    assert!(Cli::try_parse_from(["no-mistakes", "check", "--effort", "medium"]).is_err());
}
