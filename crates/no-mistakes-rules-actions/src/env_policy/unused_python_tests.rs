use super::*;
use tests::*;

#[test]
fn unused_python_aliases_are_readers_and_mapping_methods_are_unknown() {
    let python = workflow("USED", "python scripts/read.py");
    for source in [
        "from os import environ as env\nprint(env['USED'])",
        "import os as operating\nprint(operating.getenv('USED'))",
        "from os import getenv as get_env\nprint(get_env('USED'))",
    ] {
        let files = MemoryFiles([("scripts/read.py", source)].into());
        assert_eq!(unused_result(&python, files).0, 0, "{source}");
    }
    let files = MemoryFiles(
        [(
            "scripts/read.py",
            "import os\nprint(list(os.environ.keys()))",
        )]
        .into(),
    );
    let result = unused_result(&python, files);
    assert_eq!((result.0, result.1), (0, 1), "{result:?}");
}

#[test]
fn unused_nested_shell_scripts_inherit_the_step_working_directory() {
    let source = "env:\n  USED: value\njobs:\n  build:\n    steps:\n      - working-directory: scripts\n        run: ./read.sh\n";
    let files = MemoryFiles(
        [
            ("scripts/read.sh", "./nested.sh"),
            ("scripts/nested.sh", "echo $USED"),
        ]
        .into(),
    );
    let result = unused_result(source, files);
    assert_eq!((result.0, result.1), (0, 0), "{result:?}");
}

#[test]
fn unused_python_shell_steps_are_scanned_as_python() {
    let source = "env:\n  USED: value\njobs:\n  build:\n    steps:\n      - shell: python\n        run: |\n          import os\n          print(os.environ['USED'])\n";
    let result = unused_result(source, empty_files());
    assert_eq!((result.0, result.1), (0, 0), "{result:?}");
}

#[test]
fn unused_scans_expressions_inside_tracked_actions() {
    let workflow =
        "env:\n  USED: value\njobs:\n  build:\n    steps:\n      - uses: ./.github/actions/read\n";
    let action = "runs:\n  using: composite\n  steps:\n    - run: echo ok\n      shell: bash\n      env:\n        LOCAL: ${{ env.USED }}\n";
    let files = MemoryFiles([(".github/actions/read/action.yml", action)].into());
    let result = unused_result(workflow, files);
    assert_eq!((result.0, result.1), (0, 0), "{result:?}");
}

#[test]
fn unused_python_dynamic_accesses_writes_and_method_edges() {
    let python = workflow("UNUSED", "python scripts/read.py");
    for source in [
        "import os\nkey = 'UNUSED'\nprint(os.environ[key])",
        "import os\nkey = 'UNUSED'\nprint(os.environ.get(key))",
        "import os\nkey = 'UNUSED'\nprint(os.getenv(key))",
        "import os\nprint(os.environ.pop('UNUSED'))",
        "from os import environ\nprint(environ)",
        "print(os.environ['UNUSED'])",
    ] {
        let files = MemoryFiles([("scripts/read.py", source)].into());
        let result = unused_result(&python, files);
        assert_eq!((result.0, result.1), (0, 1), "{source}: {result:?}");
    }
    let files = MemoryFiles([("scripts/read.py", "import os\nos.environ['UNUSED'] = 'x'")].into());
    let result = unused_result(&python, files);
    assert_eq!((result.0, result.1), (1, 0), "{result:?}");
}

#[test]
fn unused_python_import_shadowing_shapes_are_unknown() {
    let python = workflow("UNUSED", "python scripts/read.py");
    for source in [
        "import sys as os",
        "from sys import path as environ",
        "os, x = None, None",
        "[os] = [None]",
        "*os, x = [None, None]",
        "os += 1",
        "os: int = 1",
        "del os",
        "for os in []:\n    pass",
        "with open(__file__) as os:\n    pass",
        "def os():\n    pass",
        "def read(os):\n    pass",
        "class os:\n    pass",
    ] {
        let files = MemoryFiles([("scripts/read.py", source)].into());
        let result = unused_result(&python, files);
        assert_eq!((result.0, result.1), (0, 1), "{source}: {result:?}");
    }
}

#[test]
fn unused_python_call_tail_arguments_are_scanned() {
    let python = workflow("USED", "python scripts/read.py");
    let files = MemoryFiles(
        [(
            "scripts/read.py",
            "import os\nprint(os.getenv('USED', os.environ.get('FALLBACK')))",
        )]
        .into(),
    );
    let result = unused_result(&python, files);
    assert_eq!((result.0, result.1), (0, 0), "{result:?}");
}
