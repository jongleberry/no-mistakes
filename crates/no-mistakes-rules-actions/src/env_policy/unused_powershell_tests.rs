use super::*;
use tests::*;

#[test]
fn unused_powershell_comments_literals_and_escapes_are_not_readers() {
    for script in [
        "# $env:UNUSED",
        "<# $env:UNUSED #>",
        "echo '$env:UNUSED'",
        "echo \"`$env:UNUSED\"",
    ] {
        let source = format!(
            "env:\n  UNUSED: value\njobs:\n  build:\n    steps:\n      - run: |\n          {script}\n        shell: pwsh\n"
        );
        let result = unused_result(&source, empty_files());
        assert_eq!(result.0, 1, "{script}: {result:?}");
    }
    let source = "env:\n  USED: value\njobs:\n  build:\n    steps:\n      - run: echo \"$env:USED\"\n        shell: pwsh\n";
    assert_eq!(unused_result(source, empty_files()).0, 0);
    let source = "env:\n  USED: value\njobs:\n  build:\n    steps:\n      - run: echo \"${env:USED}\"\n        shell: pwsh\n";
    assert_eq!(unused_result(source, empty_files()).0, 0);
}

#[test]
fn unused_powershell_whole_or_dynamic_environment_is_unknown() {
    for script in ["echo ${env:*}", "echo ${env:$name}", "echo $env:"] {
        let source = format!(
            "env:\n  UNUSED: value\njobs:\n  build:\n    steps:\n      - run: |\n          {script}\n        shell: pwsh\n"
        );
        let result = unused_result(&source, empty_files());
        assert_eq!((result.0, result.1), (0, 1), "{script}: {result:?}");
    }
}

#[test]
fn unused_powershell_write_only_environment_is_not_a_reader() {
    let source = "env:\n  WRITE_ONLY: value\njobs:\n  build:\n    steps:\n      - run: |\n          $env:WRITE_ONLY = 'x'\n        shell: pwsh\n";
    let result = unused_result(source, empty_files());
    assert_eq!((result.0, result.1), (1, 0), "{result:?}");
}

fn pwsh_result(script: &str) -> (usize, usize, Vec<String>) {
    let source = format!(
        "env:\n  UNUSED: value\njobs:\n  build:\n    steps:\n      - run: |\n          {script}\n        shell: pwsh\n"
    );
    unused_result(&source, empty_files())
}

#[test]
fn unused_powershell_invocations_that_can_hide_code_are_unknown() {
    for script in [
        "./script.ps1",
        ". ./script.ps1",
        "pwsh -File script.ps1",
        "node script.js",
        "bash -c 'echo hi'",
        "npm run build",
        "pnpm run build",
        "deno task build",
        "& $COMMAND",
    ] {
        let result = pwsh_result(script);
        assert_eq!((result.0, result.1), (0, 1), "{script}: {result:?}");
    }
    let result = pwsh_result("echo hi");
    assert_eq!((result.0, result.1), (1, 0), "{result:?}");
}

#[test]
fn unused_powershell_parse_errors_are_unknown() {
    let result = pwsh_result("echo \"unterminated");
    assert_eq!((result.0, result.1), (0, 1), "{result:?}");
}

#[test]
fn external_programs_are_unseen_readers_in_powershell_steps() {
    for (var, script) in [
        ("GH_TOKEN", "gh pr list"),
        ("NODE_AUTH_TOKEN", "npm publish"),
        ("CARGO_TERM_COLOR", "cargo build"),
        ("AWS_REGION", "aws s3 ls"),
    ] {
        let source = format!(
            "env:\n  {var}: value\njobs:\n  build:\n    steps:\n      - run: |\n          {script}\n        shell: pwsh\n"
        );
        let result = unused_result(&source, empty_files());
        assert_eq!((result.0, result.1), (0, 1), "{script}: {result:?}");
    }
}

#[test]
fn external_programs_are_unseen_readers_in_powershell_pipes_and_conditions() {
    for script in [
        "gh pr list | Out-Null",
        "if (gh pr list) { echo hi }",
        "echo hi; gh pr list",
    ] {
        let source = format!(
            "env:\n  GH_TOKEN: value\njobs:\n  build:\n    steps:\n      - run: |\n          {script}\n        shell: pwsh\n"
        );
        let result = unused_result(&source, empty_files());
        assert_eq!((result.0, result.1), (0, 1), "{script}: {result:?}");
    }
}
