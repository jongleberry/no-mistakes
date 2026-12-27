fn help_text(args: &[&str]) -> String {
    let command = super::cli_command()
        .color(clap::ColorChoice::Never)
        .term_width(200);
    let command_args = std::iter::once("no-mistakes").chain(args.iter().copied());
    match command.try_get_matches_from(command_args) {
        Err(error) => error.to_string(),
        Ok(_) => panic!("expected --help to render for {args:?}"),
    }
}

#[test]
fn lockfile_diff_head_help_defaults_to_the_working_tree() {
    let help = help_text(&["lockfile", "diff", "--help"]);
    assert!(help.contains("defaults to the working-tree file"), "{help}");
    assert!(
        !help.contains("defaults to HEAD"),
        "omitted --head reads the working tree, not HEAD:\n{help}"
    );
}

#[test]
fn format_help_states_a_per_command_default() {
    let help = help_text(&["check", "--help"]);
    assert!(
        help.contains("Default is per command"),
        "Format values must not claim one universal default:\n{help}"
    );
    assert!(
        help.contains("`resolve_format` uses JSON when stdout is not a terminal"),
        "{help}"
    );
    assert!(
        help.contains("`resolve_format` uses this on a terminal"),
        "{help}"
    );
    assert!(!help.contains("Default when stdout is not a TTY"), "{help}");
    assert!(!help.contains("default on TTY"), "{help}");
    assert!(
        help.contains("default: human"),
        "check keeps its explicit human default when piped:\n{help}"
    );
}

#[test]
fn graph_format_help_keeps_the_terminal_default() {
    let help = help_text(&["dependencies", "--help"]);
    assert!(
        help.contains("Defaults to human on TTY, json on non-TTY"),
        "{help}"
    );
}

#[test]
fn omitted_tsconfig_help_uses_the_covering_config() {
    for command in ["dependencies", "dependents", "related"] {
        let help = help_text(&[command, "--help"]);
        assert!(
            help.contains(
                "each importing file uses the nearest visible config whose files/include/exclude cover it, or the nearest valid ancestor config when none covers it"
            ),
            "{command}:\n{help}"
        );
        assert!(!help.contains("searches upward"), "{command}:\n{help}");
    }

    let symbols = help_text(&["symbols", "--help"]);
    assert!(
        symbols.contains(
            "each file uses the config that owns it among the discovered configs; otherwise the root tsconfig"
        ),
        "{symbols}"
    );
    assert!(!symbols.contains("searches upward"), "{symbols}");

    let resolve_check = help_text(&["resolve-check", "--help"]);
    assert!(
        resolve_check.contains("selects the nearest tsconfig above the file"),
        "{resolve_check}"
    );
    assert!(
        !resolve_check.contains("searches upward"),
        "{resolve_check}"
    );
}

#[test]
fn top_level_help_points_agents_at_the_skills() {
    let help = help_text(&["--help"]);
    assert!(
        help.contains(
            "Are you an AI? Use these resources ONLY IF your task specifically asks you to:"
        ),
        "{help}"
    );
    assert!(
        help.contains(
            "SKIP if the no-mistakes skill is already in your context. Otherwise run: no-mistakes skill no-mistakes"
        ),
        "{help}"
    );
    assert!(help.contains("List them with: no-mistakes skill"), "{help}");
    let subcommand = help_text(&["skill", "--help"]);
    assert!(!subcommand.contains("Are you an AI?"), "{subcommand}");
}

#[test]
fn graph_help_lists_the_additional_test_filters() {
    let help = help_text(&["dependents", "--help"]);
    let (_, test) = help
        .split_once("--test <FRAMEWORK>")
        .expect("--test option");
    let description = test.split("\n\n").next().unwrap();
    let frameworks = include_str!("../../../../test-cases/graph-help/additional-frameworks.txt");
    assert!(
        frameworks.lines().next().is_some(),
        "empty framework fixture"
    );
    for framework in frameworks.lines() {
        assert!(
            description
                .split(|c: char| !c.is_alphabetic())
                .any(|word| word == framework),
            "{framework}: {description}"
        );
    }
}

#[test]
fn plan_help_distinguishes_generic_and_framework_entrypoints() {
    let help = help_text(&["tests", "plan", "--help"]);
    assert!(help.contains("Generic plans require --symbols"), "{help}");
    assert!(help.contains("Named framework plans warn"), "{help}");
}
