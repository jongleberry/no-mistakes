#[test]
fn package_runner_options_keep_the_script_path_or_report_a_directory_override() {
    use super::{interpreter_script_arg, ScriptArg};
    use crate::download_integrity::words;
    use std::path::PathBuf;

    let source = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-workflow-script-paths/fixture/runner-options/commands.sh"),
    )
    .unwrap();
    let commands = words::parse(&source);
    let actual: Vec<_> = commands
        .commands
        .iter()
        .map(
            |command| match interpreter_script_arg(&command.words[0].text, &command.words, 1) {
                Some(ScriptArg::Unsupported(word)) => ("unsupported", word.text.as_str()),
                Some(ScriptArg::BunPath(word, ..) | ScriptArg::Path(word)) => {
                    ("script", word.text.as_str())
                }
                Some(ScriptArg::DirectoryFlag(word)) => ("directory", word.text.as_str()),
                None => ("none", ""),
            },
        )
        .collect();
    assert_eq!(
        actual,
        [
            ("directory", "--filter"),
            ("script", "scripts/build.mjs"),
            ("directory", "-Capps/tools"),
            ("script", "scripts/root.mjs"),
            ("none", ""),
            ("script", "scripts/silent.mjs"),
            ("directory", "--dir"),
            ("script", "scripts/unit.test.ts"),
            ("script", "scripts/lint.ts"),
            ("script", "scripts/format.ts"),
            ("script", "scripts/entry.ts"),
            ("none", ""),
            ("directory", "--filter=web"),
            ("directory", "-F"),
            ("directory", "-r"),
            ("directory", "--recursive"),
            ("directory", "--filter-prod"),
            ("directory", "-w"),
            ("directory", "--workspace=web"),
            ("directory", "--workspaces"),
            ("directory", "--filter"),
            ("none", ""),
            ("none", ""),
            ("none", ""),
            ("script", "scripts/root.mjs"),
            ("script", "scripts/plain.mjs"),
            ("directory", "-ws"),
            ("directory", "--workspace=web"),
            ("directory", "-w"),
            ("script", "scripts/plain.mjs"),
            ("script", "build"),
            ("script", "build"),
            ("directory", "--filter"),
            ("directory", "--filter"),
            ("unsupported", "--unknown"),
            ("script", "scripts/build.ts"),
            ("script", "scripts/inline.ts"),
        ]
    );
}

#[test]
fn bun_build_preserves_entries_and_stops_at_unknown_option_values() {
    use crate::workflow_script_paths::scripts::{scan_script_in_shell, ScriptHitKind, WorkingDir};

    let script = include_str!(
        "../../../../../test-cases/rules/github-actions-workflow-script-paths/fixture/runner-options/bun-build.sh"
    );
    let hits = scan_script_in_shell(
        script,
        WorkingDir::Known(String::new()),
        &["scripts".to_string()],
        None,
        true,
    );
    let actual: Vec<_> = hits
        .iter()
        .map(|hit| match &hit.kind {
            ScriptHitKind::Invocation { path, .. } => ("entry", path.as_str()),
            ScriptHitKind::Unanalyzable { token, .. } => ("unsupported", token.as_str()),
        })
        .collect();
    assert_eq!(
        actual,
        [
            ("entry", "scripts/first.ts"),
            ("entry", "scripts/second.ts"),
            ("unsupported", "--unknown"),
        ]
    );
}
