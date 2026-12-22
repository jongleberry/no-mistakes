use super::*;
use tests::*;

fn workflow_with_runs_on(env: &str, runs_on: &str, script: &str) -> String {
    let indented = script.replace('\n', "\n          ");
    format!(
        "env:\n  {env}: value\njobs:\n  build:\n    runs-on: {runs_on}\n    steps:\n      - run: |\n          {indented}\n"
    )
}

#[test]
fn bare_if_expression_is_scanned_in_workflows_and_composite_actions() {
    let step_if = "env:\n  USED: value\njobs:\n  build:\n    steps:\n      - if: env.USED == 'value'\n        run: echo ok\n";
    assert_eq!(unused_result(step_if, empty_files()).0, 0);
    let job_if = "env:\n  USED: value\njobs:\n  build:\n    if: env.USED == 'value'\n    steps:\n      - run: echo ok\n";
    assert_eq!(unused_result(job_if, empty_files()).0, 0);
    let bracket = "env:\n  USED: value\njobs:\n  build:\n    steps:\n      - if: env['USED'] == 'value'\n        run: echo ok\n";
    assert_eq!(unused_result(bracket, empty_files()).0, 0);
    let composite = "env:\n  USED: value\nruns:\n  using: composite\n  steps:\n    - if: env.USED == 'value'\n      run: echo ok\n      shell: bash\n";
    assert_eq!(unused_result(composite, empty_files()).0, 0);
    let unread = "env:\n  UNUSED: value\njobs:\n  build:\n    steps:\n      - if: env.OTHER == 'value'\n        run: echo ok\n";
    assert_eq!(unused_result(unread, empty_files()).0, 1);
    let dynamic = "env:\n  MAYBE: value\njobs:\n  build:\n    steps:\n      - if: env == 'value'\n        run: echo ok\n";
    let result = unused_result(dynamic, empty_files());
    assert_eq!(result.1, 1, "{result:?}");
}

#[test]
fn default_shell_follows_runs_on_and_unknown_runner_tolerates_bash() {
    let if_fi = "if [ -f x ]; then\n  echo ok\nfi";
    let unknown = workflow_with_runs_on("UNUSED", "self-hosted", if_fi);
    let result = unused_result(&unknown, empty_files());
    assert_eq!((result.0, result.1), (1, 0), "unknown: {result:?}");
    let ubuntu = workflow_with_runs_on("UNUSED", "ubuntu-latest", if_fi);
    let result = unused_result(&ubuntu, empty_files());
    assert_eq!((result.0, result.1), (1, 0), "ubuntu: {result:?}");
    let macos = workflow_with_runs_on("UNUSED", "macos-latest", if_fi);
    let result = unused_result(&macos, empty_files());
    assert_eq!((result.0, result.1), (1, 0), "macos: {result:?}");
    let windows = workflow_with_runs_on("MAYBE", "windows-latest", if_fi);
    let result = unused_result(&windows, empty_files());
    assert_eq!(result.1, 1, "windows: {result:?}");
    let windows_read = workflow_with_runs_on("USED", "windows-latest", "echo $env:USED");
    let result = unused_result(&windows_read, empty_files());
    assert_eq!((result.0, result.1), (0, 0), "windows read: {result:?}");
    let windows_unused = workflow_with_runs_on("UNUSED", "windows-latest", "echo $env:OTHER");
    let result = unused_result(&windows_unused, empty_files());
    assert_eq!((result.0, result.1), (1, 0), "windows unused: {result:?}");
    let ubuntu_pwsh_text = workflow_with_runs_on("UNUSED", "ubuntu-latest", "echo $env:UNUSED");
    let result = unused_result(&ubuntu_pwsh_text, empty_files());
    assert_eq!((result.0, result.1), (1, 0), "ubuntu pwsh text: {result:?}");
}

#[test]
fn shell_and_working_directory_resolve_step_job_workflow() {
    let job_default = "env:\n  USED: value\njobs:\n  build:\n    defaults:\n      run:\n        shell: pwsh\n    steps:\n      - run: echo \"$env:USED\"\n";
    assert_eq!(unused_result(job_default, empty_files()).0, 0);
    let step_overrides_job = "env:\n  UNUSED: value\njobs:\n  build:\n    defaults:\n      run:\n        shell: pwsh\n    steps:\n      - run: echo \"$env:UNUSED\"\n        shell: bash\n";
    let result = unused_result(step_overrides_job, empty_files());
    assert_eq!(result.0, 1, "{result:?}");
    let workflow_default = "env:\n  USED: value\ndefaults:\n  run:\n    shell: pwsh\njobs:\n  build:\n    steps:\n      - run: echo \"$env:USED\"\n";
    assert_eq!(unused_result(workflow_default, empty_files()).0, 0);
    let job_overrides_workflow = "env:\n  USED: value\ndefaults:\n  run:\n    shell: bash\njobs:\n  build:\n    defaults:\n      run:\n        shell: pwsh\n    steps:\n      - run: echo \"$env:USED\"\n";
    assert_eq!(unused_result(job_overrides_workflow, empty_files()).0, 0);
    let job_dir = "env:\n  USED: value\njobs:\n  build:\n    defaults:\n      run:\n        working-directory: scripts\n    steps:\n      - run: ./read.sh\n";
    let files = MemoryFiles([("scripts/read.sh", "echo $USED")].into());
    assert_eq!(unused_result(job_dir, files).0, 0);
}

#[test]
fn javascript_action_pre_and_post_are_scanned() {
    for (entry, key) in [
        ("pre", "PRE_USED"),
        ("main", "MAIN_USED"),
        ("post", "POST_USED"),
    ] {
        let action = format!("runs:\n  using: node20\n  {entry}: dist/index.js\n");
        let files = MemoryFiles(
            [("dist/index.js", "console.log(process.env.PRE_USED || process.env.MAIN_USED || process.env.POST_USED)")]
                .into(),
        );
        let workflow =
            format!("env:\n  {key}: value\njobs:\n  build:\n    steps:\n      - uses: ./tool\n");
        let mut files = files;
        files
            .0
            .insert("tool/action.yml", Box::leak(action.into_boxed_str()));
        assert_eq!(unused_result(&workflow, files).0, 0, "{entry}");
    }
}

#[test]
fn whole_environment_shell_builtins_are_opaque() {
    for (script, expect_opaque) in [
        ("env", true),
        ("env > .env", true),
        ("env -i", true),
        ("set", true),
        ("export", true),
        ("export -p", true),
        ("declare", true),
        ("declare -p", true),
        ("typeset -p", true),
        ("export USED", false),
        ("export USED=value", false),
        ("set -euo pipefail", false),
    ] {
        let source = workflow("MAYBE_USED", script);
        let result = unused_result(&source, empty_files());
        if expect_opaque {
            assert_eq!((result.0, result.1), (0, 1), "{script}: {result:?}");
        } else {
            assert_eq!((result.0, result.1), (1, 0), "{script}: {result:?}");
        }
    }
}

#[test]
fn python_environ_write_and_delete_keys_are_visited() {
    let python = "env:\n  USED: value\njobs:\n  build:\n    steps:\n      - run: python scripts/write_key.py\n";
    let files = MemoryFiles(
        [(
            "scripts/write_key.py",
            "import os\nos.environ[os.environ['USED']] = 'x'",
        )]
        .into(),
    );
    assert_eq!(unused_result(python, files).0, 0);
    let files = MemoryFiles(
        [(
            "scripts/write_key.py",
            "import os\nos.environ[os.getenv('USED')] = 'x'",
        )]
        .into(),
    );
    assert_eq!(unused_result(python, files).0, 0);
    let files = MemoryFiles(
        [(
            "scripts/write_key.py",
            "import os\ndel os.environ[os.environ['USED']]",
        )]
        .into(),
    );
    assert_eq!(unused_result(python, files).0, 0);
    let unread = "env:\n  UNUSED: value\njobs:\n  build:\n    steps:\n      - run: python scripts/write_key.py\n";
    let files = MemoryFiles(
        [(
            "scripts/write_key.py",
            "import os\nos.environ['OTHER'] = 'x'",
        )]
        .into(),
    );
    assert_eq!(unused_result(unread, files).0, 1);
}

#[test]
fn global_and_require_process_env_reads_count() {
    let js =
        "env:\n  USED: value\njobs:\n  build:\n    steps:\n      - run: node scripts/read.js\n";
    for source in [
        "console.log(globalThis.process.env.USED)",
        "console.log(global.process.env.USED)",
        "console.log(require('node:process').env.USED)",
        "console.log(require('process').env.USED)",
        "console.log(globalThis.process.env['USED'])",
    ] {
        let files = MemoryFiles([("scripts/read.js", source)].into());
        assert_eq!(unused_result(js, files).0, 0, "{source}");
    }
    let unread =
        "env:\n  UNUSED: value\njobs:\n  build:\n    steps:\n      - run: node scripts/read.js\n";
    let files = MemoryFiles(
        [(
            "scripts/read.js",
            "console.log(globalThis.process.env.OTHER)",
        )]
        .into(),
    );
    assert_eq!(unused_result(unread, files).0, 1);
}
