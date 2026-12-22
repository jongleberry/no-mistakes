use super::*;
use tests::*;

#[test]
fn unused_scans_local_actions_and_reusable_workflows() {
    let workflow =
        "env:\n  USED: value\njobs:\n  build:\n    steps:\n      - uses: ./.github/actions/read\n";
    let action = "runs:\n  using: composite\n  steps:\n    - run: echo $USED\n      shell: bash\n";
    let files = MemoryFiles([(".github/actions/read/action.yml", action)].into());
    assert_eq!(unused_result(workflow, files).0, 0);

    let workflow =
        "env:\n  USED: value\njobs:\n  build:\n    steps:\n      - uses: ./.github/actions/read\n";
    let action = "runs:\n  using: node20\n  main: ./dist/index.js\n";
    let files = MemoryFiles(
        [
            (".github/actions/read/action.yml", action),
            (
                ".github/actions/read/dist/index.js",
                "console.log(process.env.USED)",
            ),
        ]
        .into(),
    );
    assert_eq!(unused_result(workflow, files).0, 0);

    let caller = "env:\n  USED: value\njobs:\n  call:\n    uses: ./.github/workflows/called.yml\n";
    let reusable = "on:\n  workflow_call:\njobs:\n  read:\n    steps:\n      - run: echo $USED\n";
    let files = MemoryFiles([(".github/workflows/called.yml", reusable)].into());
    assert_eq!(unused_result(caller, files).0, 0);
}

#[test]
fn unused_nested_action_opacity_and_depth_are_unknown() {
    let workflow = "env:\n  UNUSED: value\njobs:\n  build:\n    steps:\n      - uses: ./.github/actions/missing\n";
    let result = unused_result(workflow, empty_files());
    assert_eq!((result.0, result.1), (0, 1), "{result:?}");

    let workflow = "env:\n  UNUSED: value\njobs:\n  build:\n    steps:\n      - uses: ./.github/actions/remote\n";
    let action = "runs:\n  using: composite\n  steps:\n    - uses: actions/checkout@v5\n";
    let files = MemoryFiles([(".github/actions/remote/action.yml", action)].into());
    let result = unused_result(workflow, files);
    assert_eq!((result.0, result.1), (0, 1), "{result:?}");
}

#[test]
fn unused_write_only_and_shadowed_process_are_not_readers() {
    let workflow = workflow("UNUSED", "node scripts/write.js");
    for source in [
        "process.env.UNUSED = 'x'",
        "const process={env:{UNUSED:'x'}};console.log(process.env.UNUSED)",
    ] {
        let files = MemoryFiles([("scripts/write.js", source)].into());
        let result = unused_result(&workflow, files);
        assert_eq!((result.0, result.1), (1, 0), "{source}: {result:?}");
    }
}

#[test]
fn unused_shadowed_env_is_unknown_instead_of_clean_or_unused() {
    let source = "env:\n  SHADOWED: outer\njobs:\n  build:\n    env:\n      SHADOWED: inner\n    steps:\n      - run: echo $SHADOWED\n";
    let result = unused_result(source, empty_files());
    assert_eq!((result.0, result.1), (0, 1), "{result:?}");
    assert!(result.2.iter().any(|message| message.contains("shadowed")));
}

#[test]
fn unsupported_nested_and_overdeep_script_files_are_unknown() {
    let source = workflow("UNUSED", "./scripts/read.txt");
    let files = MemoryFiles([("scripts/read.txt", "echo text")].into());
    let result = unused_result(&source, files);
    assert_eq!((result.0, result.1), (0, 1), "{result:?}");

    let source = workflow("UNUSED", "./scripts/read.sh");
    let files = MemoryFiles([("scripts/read.sh", "./$SCRIPT")].into());
    let result = unused_result(&source, files);
    assert_eq!((result.0, result.1), (0, 1), "{result:?}");

    let files = MemoryFiles(
        [
            ("scripts/one.sh", "./scripts/two.sh"),
            ("scripts/two.sh", "./scripts/three.sh"),
            ("scripts/three.sh", "./scripts/four.sh"),
            ("scripts/four.sh", "./scripts/five.sh"),
            ("scripts/five.sh", "./scripts/six.sh"),
            ("scripts/six.sh", "echo done"),
        ]
        .into(),
    );
    let result = unused_result(&workflow("UNUSED", "./scripts/one.sh"), files);
    assert_eq!((result.0, result.1), (0, 1), "{result:?}");
}

#[test]
fn reusable_workflow_file_failures_are_unknown() {
    let caller =
        "env:\n  UNUSED: value\njobs:\n  call:\n    uses: ./.github/workflows/called.yml\n";
    for (name, content) in [
        ("missing", None),
        ("invalid", Some("jobs: [\n")),
        ("nonmapping", Some("- item\n")),
    ] {
        let mut entries = std::collections::BTreeMap::new();
        if let Some(content) = content {
            entries.insert(".github/workflows/called.yml", content);
        }
        let result = unused_result(caller, MemoryFiles(entries));
        assert_eq!((result.0, result.1), (0, 1), "{name}: {result:?}");
    }
}

#[test]
fn javascript_and_runtime_action_shape_failures_are_unknown() {
    for (path, action) in [
        (
            ".github/actions/no-main/action.yml",
            "runs:\n  using: node20\n",
        ),
        (
            ".github/actions/outside/action.yml",
            "runs:\n  using: node20\n  main: ../../../../outside.js\n",
        ),
        (
            ".github/actions/docker/action.yml",
            "runs:\n  using: docker\n  image: Dockerfile\n",
        ),
        (
            ".github/actions/no-using/action.yml",
            "runs:\n  steps: []\n",
        ),
    ] {
        let uses = path.rsplit_once('/').map(|(base, _)| base).unwrap();
        let workflow =
            format!("env:\n  UNUSED: value\njobs:\n  build:\n    steps:\n      - uses: ./{uses}\n");
        let files = MemoryFiles([(path, action)].into());
        let result = unused_result(&workflow, files);
        assert_eq!((result.0, result.1), (0, 1), "{path}: {result:?}");
    }
}

#[test]
fn deeply_nested_local_actions_hit_the_analysis_depth_limit() {
    let workflow =
        "env:\n  UNUSED: value\njobs:\n  build:\n    steps:\n      - uses: ./.github/actions/a1\n";
    let files = MemoryFiles(
        [
            (
                ".github/actions/a1/action.yml",
                "runs:\n  using: composite\n  steps:\n    - uses: ./.github/actions/a2\n",
            ),
            (
                ".github/actions/a2/action.yml",
                "runs:\n  using: composite\n  steps:\n    - uses: ./.github/actions/a3\n",
            ),
            (
                ".github/actions/a3/action.yml",
                "runs:\n  using: composite\n  steps:\n    - uses: ./.github/actions/a4\n",
            ),
            (
                ".github/actions/a4/action.yml",
                "runs:\n  using: composite\n  steps:\n    - uses: ./.github/actions/a5\n",
            ),
            (
                ".github/actions/a5/action.yml",
                "runs:\n  using: composite\n  steps:\n    - uses: ./.github/actions/a6\n",
            ),
            (
                ".github/actions/a6/action.yml",
                "runs:\n  using: composite\n  steps:\n    - run: echo done\n      shell: bash\n",
            ),
        ]
        .into(),
    );
    let result = unused_result(workflow, files);
    assert_eq!((result.0, result.1), (0, 1), "{result:?}");
}

#[test]
fn external_programs_are_unseen_readers_in_composite_actions() {
    for (var, script) in [
        ("GH_TOKEN", "gh pr list"),
        ("NODE_AUTH_TOKEN", "npm publish"),
        ("CARGO_TERM_COLOR", "cargo build"),
        ("AWS_REGION", "aws s3 ls"),
    ] {
        let action: &'static str = Box::leak(
            format!(
                "runs:\n  using: composite\n  steps:\n    - run: {script}\n      shell: bash\n"
            )
            .into_boxed_str(),
        );
        let files = MemoryFiles([(".github/actions/tool/action.yml", action)].into());
        let workflow = format!(
            "env:\n  {var}: value\njobs:\n  build:\n    steps:\n      - uses: ./.github/actions/tool\n"
        );
        let result = unused_result(&workflow, files);
        assert_eq!((result.0, result.1), (0, 1), "{script}: {result:?}");
    }
}
