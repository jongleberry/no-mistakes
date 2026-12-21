use super::*;

#[test]
fn test_alias_accepts_root_diagnostics_flags_at_every_command_boundary() {
    let aliases = leaf_paths(&Cli::command())
        .into_iter()
        .filter(|leaf| leaf.first().is_some_and(|command| command == "tests"))
        .map(|mut leaf| {
            leaf[0] = "test".to_string();
            leaf
        })
        .collect::<Vec<_>>();
    assert_eq!(aliases.len(), 7, "update the tests/test alias leaf matrix");

    for leaf in aliases {
        for flag in ["--timings", "--verbose-timings", "--progress"] {
            for insertion in 0..=leaf.len() {
                let mut argv = vec!["no-mistakes".to_string()];
                argv.extend(leaf.iter().cloned());
                argv.insert(insertion + 1, flag.to_string());
                argv.push("--help".to_string());
                let Err(error) = Cli::try_parse_from(&argv) else {
                    panic!("--help must stop parsing for {argv:?}");
                };
                assert_eq!(error.kind(), ErrorKind::DisplayHelp, "{argv:?}: {error}");
            }
        }
    }
}

#[test]
fn cargo_live_why_requires_one_change_and_no_saved_plan() {
    let base = [
        "no-mistakes",
        "tests",
        "why",
        "tests/probe.rs",
        "--framework",
        "cargo",
    ];
    assert_eq!(
        Cli::try_parse_from(base).err().unwrap().kind(),
        ErrorKind::MissingRequiredArgument
    );
    for flag in ["--plan", "--tsconfig"] {
        let args = base
            .into_iter()
            .chain(["--changed", "src/lib.rs", flag, "input.json"]);
        assert_eq!(
            Cli::try_parse_from(args).err().unwrap().kind(),
            ErrorKind::ArgumentConflict
        );
    }
}
