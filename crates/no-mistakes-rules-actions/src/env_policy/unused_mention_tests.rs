use super::*;
use tests::*;

fn step(env: &str, shell: &str, script: &str) -> String {
    format!(
        "jobs:\n  build:\n    env:\n      {env}: value\n    steps:\n      - shell: {shell}\n        run: |\n          {script}\n"
    )
}

fn outcome(source: &str) -> (usize, usize) {
    let result = unused_result(source, empty_files());
    (result.0, result.1)
}

#[test]
fn a_name_mentioned_without_a_recognized_reader_is_unproven_and_placed() {
    for (name, script) in [
        ("REPORT", "echo done >> \"$REPORT\""),
        ("FALLBACK", "echo \"${NAME:-$FALLBACK}\""),
        ("WORK_DIR", "trap 'rm -rf \"$WORK_DIR\"' EXIT"),
        ("REPORT", "# Report goes here"),
    ] {
        let source = step(name, "bash", script);
        let result = unused_result(&source, empty_files());
        assert_eq!((result.0, result.1), (0, 1), "{script}: {result:?}");
        assert!(result.2[0].contains("steps[0].run"), "{result:?}");
    }
}

#[test]
fn a_mention_is_a_whole_word_ignoring_case() {
    for script in ["echo REPORT_2 MY-REPORT REPORTS", "echo ok"] {
        assert_eq!(outcome(&step("REPORT", "bash", script)), (1, 0), "{script}");
    }
    let file = MemoryFiles([("scripts/a.sh", "# Report\n")].into());
    let source = step("REPORT", "bash", "./scripts/a.sh");
    let result = unused_result(&source, file);
    assert_eq!((result.0, result.1), (0, 1), "{result:?}");
    assert!(result.2[0].contains("scripts/a.sh"), "{result:?}");
    let key = "env:\n  REPORT: value\njobs:\n  report:\n    steps:\n      - run: echo ok\n";
    assert_eq!(outcome(key), (0, 1));
}

#[test]
fn whole_environment_powershell_reads_are_opaque() {
    for script in [
        "Get-ChildItem Env:",
        "Get-ChildItem env:\\",
        "Get-ChildItem Env:A*",
        "Get-ChildItem \"Env:$name\"",
        "[Environment]::GetEnvironmentVariables()",
        "[Environment]::GetEnvironmentVariable($name)",
        "[Environment]::GetEnvironmentVariable(\"A_$name\")",
        "./tools/echo.exe hello",
        ".\\tools\\echo.exe hello",
    ] {
        assert_eq!(outcome(&step("UNSEEN", "pwsh", script)), (0, 1), "{script}");
    }
    for script in [
        "Get-Item Env:OTHER",
        "Write-Output $env:OTHER ${env:OTHER}",
        "[Environment]::GetEnvironmentVariable('OTHER', 'Process')",
        "echo hello",
    ] {
        assert_eq!(outcome(&step("UNSEEN", "pwsh", script)), (1, 0), "{script}");
    }
}

#[test]
fn hyphenated_expression_names_are_read_whole() {
    let used = step("cache-name", "bash", "echo \"${{ env.cache-name }}\"");
    assert_eq!(outcome(&used), (0, 0));
    let bare = "env:\n  gate-name: value\njobs:\n  build:\n    steps:\n      - if: env.gate-name == 'x'\n        run: echo ok\n";
    assert_eq!(outcome(bare), (0, 0));
    let prefix = step("cache", "bash", "echo \"${{ env.cache-name }}\"");
    assert_eq!(outcome(&prefix), (1, 0));
}

#[test]
fn the_owners_own_uses_is_scanned() {
    let remote = "jobs:\n  build:\n    steps:\n      - uses: vendor/thing@v1\n        env:\n          TOKEN: value\n";
    assert_eq!(outcome(remote), (0, 1));
    let local = "jobs:\n  build:\n    steps:\n      - uses: ./a\n        env:\n          TOKEN: value\n          IDLE: value\n";
    let files = MemoryFiles(
        [
            ("a/action.yml", "runs:\n  using: node20\n  main: i.js\n"),
            ("a/i.js", "console.log(process.env.TOKEN)"),
        ]
        .into(),
    );
    let result = unused_result(local, files);
    assert_eq!((result.0, result.1), (1, 0), "{result:?}");
}

#[test]
fn an_override_hides_only_its_own_scope() {
    let read_outside = "env:\n  REGION: a\njobs:\n  a:\n    steps:\n      - run: echo \"$REGION\"\n  b:\n    env:\n      REGION: b\n    steps:\n      - run: echo \"$REGION\"\n";
    assert_eq!(outcome(read_outside), (0, 0));
    let job = "env:\n  REGION: a\njobs:\n  b:\n    env:\n      REGION: b\n    steps:\n      - run: echo \"$REGION\"\n";
    assert_eq!(outcome(job), (1, 0));
    let by_step = "jobs:\n  b:\n    env:\n      REGION: a\n    steps:\n      - env:\n          REGION: b\n        run: echo \"$REGION\"\n";
    assert_eq!(outcome(by_step), (1, 0));
    let chained = "env:\n  REGION: a\njobs:\n  b:\n    steps:\n      - env:\n          REGION: ${{ env.REGION }}-2\n        run: echo ok\n";
    assert_eq!(outcome(chained), (0, 0));
    let opts: Options = serde_yaml::from_str("unused: {allow: [REGION]}").unwrap();
    let value: Value = serde_yaml::from_str(job).unwrap();
    let (findings, undecidable) = scan::check_parsed_with_files(
        "w.yml",
        job,
        &value,
        &compile(&opts).unwrap(),
        Some(&empty_files()),
    );
    assert!(findings.is_empty() && undecidable.is_empty());
}
