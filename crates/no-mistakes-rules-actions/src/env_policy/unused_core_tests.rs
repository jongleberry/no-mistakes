use super::*;
use tests::*;

#[test]
fn unused_scopes_count_expression_shell_powershell_and_action_input_readers() {
    for (env, script) in [
        ("USED", "echo ${{ env.USED }}"),
        ("USED", "echo $USED"),
        ("USED", "echo ${USED}"),
        ("USED", "echo ${USED:-fallback}"),
        ("USED", "echo ${USED%fallback}"),
        ("USED", "echo ${USED/fallback/other}"),
        ("USED", "echo ${USED:1:2}"),
        ("USED", "echo $env:USED"),
    ] {
        assert_eq!(
            unused_result(&workflow(env, script), empty_files()).0,
            0,
            "{script}"
        );
    }
    let input = "env:\n  USED: value\njobs:\n  build:\n    steps:\n      - uses: actions/checkout@v5\n        with:\n          token: ${{ env.USED }}\n";
    assert_eq!(unused_result(input, empty_files()).0, 0);
    assert_eq!(
        unused_result(&workflow("UNUSED", "echo ok"), empty_files()).0,
        1
    );
}

#[test]
fn unused_tracked_language_readers_and_unknown_accesses() {
    let shell = workflow("USED", "./scripts/read.sh");
    let files = MemoryFiles([("scripts/read.sh", "echo $USED")].into());
    assert_eq!(unused_result(&shell, files).0, 0);

    let js = workflow("USED", "node scripts/read.js");
    let files = MemoryFiles([("scripts/read.js", "console.log(process.env.USED)")].into());
    assert_eq!(unused_result(&js, files).0, 0);
    let files = MemoryFiles([("scripts/read.js", "console.log(process.env['USED'])")].into());
    assert_eq!(unused_result(&js, files).0, 0);

    let python = workflow("USED", "python scripts/read.py");
    for source in [
        "import os\nprint(os.environ['USED'])",
        "import os\nprint(os.environ.get('USED'))",
        "import os\nprint(os.getenv('USED'))",
    ] {
        let files = MemoryFiles([("scripts/read.py", source)].into());
        assert_eq!(unused_result(&python, files).0, 0, "{source}");
    }

    let files = MemoryFiles([("scripts/read.js", "console.log(process.env[name])")].into());
    let result = unused_result(&js, files);
    assert_eq!((result.0, result.1), (0, 1), "{result:?}");
    let files = MemoryFiles([("scripts/read.py", "import os\nprint(os.environ)")].into());
    let result = unused_result(&python, files);
    assert_eq!((result.0, result.1), (0, 1), "{result:?}");
}

#[test]
fn unused_missing_remote_and_dynamic_execution_are_unknown_not_unused() {
    for script in ["./scripts/missing.sh", "echo x"] {
        let result = unused_result(&workflow("UNUSED", script), empty_files());
        if script == "echo x" {
            assert_eq!((result.0, result.1), (1, 0), "{script}: {result:?}");
        } else {
            assert_eq!((result.0, result.1), (0, 1), "{script}: {result:?}");
        }
    }
    let remote =
        "env:\n  UNUSED: value\njobs:\n  build:\n    steps:\n      - uses: actions/checkout@v5\n";
    let result = unused_result(remote, empty_files());
    assert_eq!((result.0, result.1), (0, 1), "{result:?}");
    let dynamic = workflow("UNUSED", "$RUNNER");
    let result = unused_result(&dynamic, empty_files());
    assert_eq!((result.0, result.1), (0, 1), "{result:?}");
}

#[test]
fn unused_reads_are_limited_to_the_env_scope() {
    let source = "jobs:\n  one:\n    env:\n      UNUSED: value\n    steps:\n      - run: echo one\n  two:\n    steps:\n      - run: echo $UNUSED\n";
    let result = unused_result(source, empty_files());
    assert_eq!((result.0, result.1), (1, 0), "{result:?}");
}

#[test]
fn unused_yaml_merge_key_is_not_itself_an_env_variable() {
    let source = "jobs:\n  build:\n    env:\n      <<: {HIDDEN: value}\n      MERGED: value\n    steps:\n      - run: echo ok\n";
    let result = unused_result(source, empty_files());
    assert!(
        !result
            .2
            .iter()
            .any(|message| message.contains("sets env `<<`")),
        "{result:?}"
    );
}

#[test]
fn unused_expression_brackets_quotes_boundaries_and_unknown_shapes() {
    for script in [
        "echo ${{ env['USED'] }}",
        "echo ${{ env[\"USED\"] }}",
        "echo ${{ env[ 'USED' ] }}",
        "echo ${{ 'env.NOT_A_READ' == env.USED }}",
    ] {
        let result = unused_result(&workflow("USED", script), empty_files());
        assert_eq!((result.0, result.1), (0, 0), "{script}: {result:?}");
    }
    for script in [
        "echo ${{ env[matrix.name] }}",
        "echo ${{ env }}",
        "echo ${{ env. }}",
    ] {
        let result = unused_result(&workflow("UNUSED", script), empty_files());
        assert_eq!((result.0, result.1), (0, 1), "{script}: {result:?}");
    }
    let boundary = "env:\n  UNUSED: value\njobs:\n  build:\n    steps:\n      - name: echo ${{ xenv.UNUSED }}-${{ envx.UNUSED }}\n        run: echo ok\n";
    let result = unused_result(boundary, empty_files());
    assert_eq!((result.0, result.1), (1, 0), "{result:?}");
}

#[test]
fn unused_option_compile_forms_and_allow_validation() {
    for yaml in ["unused: false", ""] {
        let opts: Options = serde_yaml::from_str(yaml).unwrap();
        assert!(compile(&opts).unwrap().unused.is_none(), "{yaml}");
    }
    let opts: Options = serde_yaml::from_str("unused:\n  allow: [TOOL_READ]\n").unwrap();
    let policy = compile(&opts).unwrap();
    assert!(policy
        .unused
        .as_ref()
        .is_some_and(|unused| unused.allow.contains("TOOL_READ")));
    let opts: Options = serde_yaml::from_str("unused:\n  allow: ['']\n").unwrap();
    assert!(compile(&opts).is_err());
}

