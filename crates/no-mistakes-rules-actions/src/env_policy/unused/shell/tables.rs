pub(super) const BUILTINS: &[&str] = &[
    ".",
    ":",
    "[",
    "[[",
    "alias",
    "bg",
    "break",
    "builtin",
    "cd",
    "continue",
    "declare",
    "dirs",
    "disown",
    "echo",
    "enable",
    "eval",
    "exit",
    "export",
    "fc",
    "fg",
    "getopts",
    "hash",
    "help",
    "jobs",
    "kill",
    "let",
    "local",
    "logout",
    "mapfile",
    "popd",
    "printf",
    "pushd",
    "pwd",
    "read",
    "readarray",
    "readonly",
    "return",
    "set",
    "shift",
    "shopt",
    "source",
    "test",
    "times",
    "trap",
    "type",
    "typeset",
    "ulimit",
    "umask",
    "unalias",
    "unset",
    "wait",
    "true",
    "false",
    "select",
    "coproc",
];

pub(super) const KEYWORDS: &[&str] = &[
    "if", "then", "else", "elif", "fi", "case", "esac", "for", "while", "until", "do", "done",
    "in", "function", "{", "}", "!", "time",
];

pub(super) const BASIC_TOOLS: &[&str] = &[
    "basename", "cat", "chmod", "chown", "cp", "cut", "date", "dirname", "echo", "grep", "head",
    "id", "ln", "ls", "mkdir", "mv", "printf", "pwd", "rm", "rmdir", "sleep", "sort", "tail",
    "touch", "tr", "uname", "uniq", "wc", "whoami",
];

pub(super) const SHELLS: &[&str] = &["bash", "sh", "zsh", "dash", "ash", "ksh", "mksh"];

pub(super) const INTERPRETERS: &[&str] = &[
    "node", "ts-node", "tsx", "python", "python3", "ruby", "perl", "deno", "bun",
];

pub(super) const SCRIPT_EXTENSIONS: &[&str] = &[
    ".sh", ".bash", ".zsh", ".js", ".mjs", ".cjs", ".ts", ".mts", ".cts", ".py", ".rb", ".pl",
];
