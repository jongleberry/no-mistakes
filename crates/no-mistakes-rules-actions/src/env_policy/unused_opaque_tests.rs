use super::*;
use tests::*;

#[test]
fn unused_python_shadowed_os_is_unknown_not_a_reader() {
    let python = workflow("UNUSED", "python scripts/read.py");
    for source in [
        "print(os.environ['UNUSED'])",
        "import os\nos = object()\nprint(os.environ['UNUSED'])",
        "import os\ndef read(os):\n    print(os.environ['UNUSED'])",
    ] {
        let files = MemoryFiles([("scripts/read.py", source)].into());
        let result = unused_result(&python, files);
        assert_eq!((result.0, result.1), (0, 1), "{source}: {result:?}");
    }
}

#[test]
fn unused_inline_interpreter_code_is_unknown_not_clean() {
    for command in [
        "node -e 'console.log(1)'",
        "node --eval='console.log(1)'",
        "python -c 'print(1)'",
        "python -m deploy_tool",
        "ruby -e 'puts 1'",
        "perl -e 'print 1'",
    ] {
        let result = unused_result(&workflow("UNUSED", command), empty_files());
        assert_eq!((result.0, result.1), (0, 1), "{command}: {result:?}");
    }
}
