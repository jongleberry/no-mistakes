#[test]
fn package_runner_options_keep_the_script_path_or_report_a_directory_override() {
    use super::{interpreter_script_arg, ScriptArg};
    use crate::codebase::rules::github_actions_download_integrity::words;

    let source = std::fs::read_to_string(
        crate::test_support::rule_fixture_root("github-actions-workflow-script-paths")
            .join("runner-options/commands.sh"),
    )
    .unwrap();
    let commands = words::parse(&source);
    let actual: Vec<_> = commands
        .commands
        .iter()
        .map(
            |command| match interpreter_script_arg("pnpm", &command.words, 1) {
                Some(ScriptArg::Path(word)) => ("script", word.text.as_str()),
                Some(ScriptArg::DirectoryFlag(word)) => ("directory", word.text.as_str()),
                None => ("none", ""),
            },
        )
        .collect();
    assert_eq!(
        actual,
        [
            ("script", "scripts/check.mjs"),
            ("script", "scripts/build.mjs"),
            ("directory", "-Capps/tools"),
            ("script", "scripts/root.mjs"),
            ("none", ""),
            ("script", "scripts/silent.mjs"),
            ("directory", "--dir"),
        ]
    );
}
