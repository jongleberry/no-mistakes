use super::*;
use tests::*;

#[test]
fn unused_respects_the_step_shell_language() {
    let bash = "env:\n  UNUSED: value\njobs:\n  build:\n    steps:\n      - run: echo \"$env:UNUSED\"\n        shell: bash\n";
    assert_eq!(unused_result(bash, empty_files()).0, 1);
    let pwsh = "env:\n  UNUSED: value\njobs:\n  build:\n    steps:\n      - run: echo \"$UNUSED\"\n        shell: pwsh\n";
    assert_eq!(unused_result(pwsh, empty_files()).0, 1);
    let pwsh_read = "env:\n  USED: value\njobs:\n  build:\n    steps:\n      - run: echo \"$env:USED\"\n        shell: pwsh\n";
    assert_eq!(unused_result(pwsh_read, empty_files()).0, 0);
    let custom = "env:\n  UNUSED: value\njobs:\n  build:\n    steps:\n      - run: echo %UNUSED%\n        shell: cmd\n";
    let result = unused_result(custom, empty_files());
    assert_eq!((result.0, result.1), (0, 1), "{result:?}");
}

#[test]
fn package_runner_scripts_are_hidden_readers() {
    for subcommand in [
        "npm run build",
        "pnpm run build",
        "yarn run build",
        "deno task build",
    ] {
        let workflow = format!(
            "jobs:
  build:
    env:
      USED: x
    steps:
      - run: {subcommand}
"
        );
        let result = unused_result(&workflow, empty_files());
        assert_eq!((result.0, result.1), (0, 1), "{subcommand}: {result:?}");
    }
}

#[test]
fn nested_literal_shell_scripts_are_scanned_and_eval_is_unknown() {
    let nested = "jobs:\n  build:\n    env:\n      USED: x\n    steps:\n      - run: bash -c 'echo \"$USED\"'\n";
    assert_eq!(unused_result(nested, empty_files()).0, 0);
    let eval = "jobs:\n  build:\n    env:\n      MAYBE_USED: x\n    steps:\n      - run: eval 'echo \"$MAYBE_USED\"'\n";
    let result = unused_result(eval, empty_files());
    assert_eq!((result.0, result.1), (0, 1), "{result:?}");
}

#[test]
fn unquoted_heredoc_variables_are_readers_and_substitutions_are_unknown() {
    let read = "jobs:\n  build:\n    env:\n      USED: x\n    steps:\n      - run: |\n          cat <<EOF\n          $USED\n          EOF\n";
    assert_eq!(unused_result(read, empty_files()).0, 0);
    let unknown = "jobs:\n  build:\n    env:\n      MAYBE_USED: x\n    steps:\n      - run: |\n          cat <<EOF\n          $(echo hi)\n          EOF\n";
    let result = unused_result(unknown, empty_files());
    assert_eq!((result.0, result.1), (0, 1), "{result:?}");
}

#[test]
fn arithmetic_and_bare_variable_shell_references_are_not_silent() {
    let arithmetic =
        "jobs:\n  build:\n    env:\n      COUNT: x\n    steps:\n      - run: echo $((COUNT + 1))\n";
    let result = unused_result(arithmetic, empty_files());
    assert_eq!((result.0, result.1), (0, 1), "{result:?}");
    let exported =
        "jobs:\n  build:\n    env:\n      EXPORT_ONLY: x\n    steps:\n      - run: export EXPORT_ONLY\n";
    assert_eq!(unused_result(exported, empty_files()).0, 1);
    let tested =
        "jobs:\n  build:\n    env:\n      USED: x\n    steps:\n      - run: test -v USED\n";
    assert_eq!(unused_result(tested, empty_files()).0, 0);
}

#[test]
fn shell_nested_command_option_edges_are_scanned_or_unknown() {
    let clean = "jobs:\n  build:\n    env:\n      USED: x\n    steps:\n      - run: bash -ec 'echo \"$USED\"'\n";
    let result = unused_result(clean, empty_files());
    assert_eq!((result.0, result.1), (0, 0), "{result:?}");
    for script in ["bash -cx 'echo hi'", "bash -c", "bash -c \"$SCRIPT\""] {
        let source = workflow("UNUSED", script);
        let result = unused_result(&source, empty_files());
        assert_eq!((result.0, result.1), (0, 1), "{script}: {result:?}");
    }
    let with_option = workflow("USED", "bash -o pipefail -c 'echo \"$USED\"'");
    let result = unused_result(&with_option, empty_files());
    assert_eq!((result.0, result.1), (0, 0), "{result:?}");
}

#[test]
fn shell_substitution_depth_parse_errors_and_arithmetic_are_unknown() {
    for script in [
        "echo \"unterminated",
        "((COUNT + 1))",
        "echo $(echo $(echo $(echo $(echo hi))))",
    ] {
        let source = workflow("UNUSED", script);
        let result = unused_result(&source, empty_files());
        assert_eq!((result.0, result.1), (0, 1), "{script}: {result:?}");
    }
}

#[test]
fn shell_runner_and_parameter_expansion_edges_are_unknown_or_readers() {
    for script in [
        "npm -- run build",
        "npm --silent run build",
        "npm $COMMAND build",
        "echo ${!UNUSED}",
    ] {
        let source = workflow("UNUSED", script);
        let result = unused_result(&source, empty_files());
        assert_eq!((result.0, result.1), (0, 1), "{script}: {result:?}");
    }
    let source = workflow("UNUSED", "npm");
    let result = unused_result(&source, empty_files());
    assert_eq!((result.0, result.1), (1, 0), "{result:?}");
    let result = unused_result(&workflow("USED", "echo ${#USED}"), empty_files());
    assert_eq!(result.0, 0, "{result:?}");
    let result = unused_result(&workflow("USED", "echo $(echo hi)"), empty_files());
    assert_eq!((result.0, result.1), (1, 0), "{result:?}");
}

#[test]
fn unquoted_heredoc_edge_expansions_are_classified() {
    let read = "jobs:\n  build:\n    env:\n      USED: x\n    steps:\n      - run: |\n          cat <<EOF\n          ${USED}\n          EOF\n";
    let result = unused_result(read, empty_files());
    assert_eq!((result.0, result.1), (0, 0), "{result:?}");
    for body in ["`echo hi`", "$(echo hi)", "${UNTERMINATED", "${$NESTED}"] {
        let source = format!(
            "jobs:\n  build:\n    env:\n      UNUSED: x\n    steps:\n      - run: |\n          cat <<EOF\n          {body}\n          EOF\n"
        );
        let result = unused_result(&source, empty_files());
        assert_eq!((result.0, result.1), (0, 1), "{body}: {result:?}");
    }
    let quoted = "jobs:\n  build:\n    env:\n      UNUSED: x\n    steps:\n      - run: |\n          cat <<'EOF'\n          $UNUSED\n          EOF\n";
    let result = unused_result(quoted, empty_files());
    assert_eq!((result.0, result.1), (1, 0), "{result:?}");
    let escaped = "jobs:\n  build:\n    env:\n      UNUSED: x\n    steps:\n      - run: |\n          cat <<EOF\n          \\$UNUSED\n          EOF\n";
    let result = unused_result(escaped, empty_files());
    assert_eq!((result.0, result.1), (1, 0), "{result:?}");
}
