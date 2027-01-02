use no_mistakes_ts_facts::runtime_flags::{
    evaluates_code, shell_evaluates_code, DENO_MODULE_FLAGS, DENO_VAL_FLAGS, MODULE_FLAGS,
    NODE_VAL_FLAGS, PERL_VAL_FLAGS, PYTHON_VAL_FLAGS, RUBY_VAL_FLAGS, SHELL_VAL_FLAGS,
    TSX_VAL_FLAGS, TS_NODE_VAL_FLAGS,
};

/// A program that runs the file it is given.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Runtime {
    Node,
    Tsx,
    TsNode,
    /// Node's flags and its own; its `-e` lists extensions.
    Nodemon,
    Bun,
    Shell,
    Deno,
    /// vitest, vite-node, jest and mocha.
    TestRunner,
    Playwright,
    Python,
    Ruby,
    Perl,
}

pub(super) const BUN_VAL_FLAGS: &[&str] = &[
    "--cwd",
    "--config",
    "-c",
    "--env-file",
    "-r",
    "--preload",
    "--require",
    "--import",
    "--conditions",
    "--tsconfig-override",
    "--outdir",
    "--outfile",
    "--root",
    "--asset",
    "--compile-exec-argv",
    "--compile-executable-path",
    "--bytecode-order",
    "--aot-order",
    "--windows-icon",
];
pub(super) const TEST_VAL_FLAGS: &[&str] = &["-c", "--config", "-r", "--require"];
pub(super) const NODEMON_VAL_FLAGS: &[&str] = &[
    "-w", "--watch", "-e", "--ext", "-i", "--ignore", "--delay", "-d", "--signal", "-x", "--exec",
    "--config",
];
const CONFIG_FLAGS: &[&str] = &["-c", "--config"];

pub(super) fn basename(word: &str) -> &str {
    word.rsplit('/').next().unwrap_or(word)
}

pub(super) fn runtime(word: &str) -> Option<Runtime> {
    Some(match basename(word) {
        // Electron reads its flags as Node does.
        "node" | "electron" | "zx" | "babel-node" => Runtime::Node,
        "tsx" | "esno" | "jiti" => Runtime::Tsx,
        "ts-node" | "ts-node-dev" | "ts-node-esm" => Runtime::TsNode,
        "nodemon" => Runtime::Nodemon,
        "bun" => Runtime::Bun,
        "bash" | "sh" | "zsh" | "dash" | "ash" | "ksh" => Runtime::Shell,
        "deno" => Runtime::Deno,
        "vitest" | "vite-node" | "jest" | "mocha" => Runtime::TestRunner,
        "playwright" => Runtime::Playwright,
        "python" | "python3" => Runtime::Python,
        "ruby" => Runtime::Ruby,
        "perl" => Runtime::Perl,
        _ => return None,
    })
}

impl Runtime {
    pub(super) fn is_subcommand(self, name: &str, word: &str) -> bool {
        match self {
            // The ones that run or build a file, not the ones that only read it.
            Self::Bun => matches!(word, "run" | "test" | "build" | "exec"),
            Self::Tsx => word == "watch",
            Self::Deno => matches!(
                word,
                "run"
                    | "test"
                    | "serve"
                    | "bench"
                    | "watch"
                    | "compile"
                    | "bundle"
                    | "transpile"
                    | "install"
            ),
            Self::TestRunner => {
                name == "vitest"
                    && matches!(
                        word,
                        "run" | "watch" | "related" | "dev" | "bench" | "list" | "doctor"
                    )
            }
            Self::Playwright => word == "test",
            Self::Node | Self::Nodemon => word == "inspect",
            Self::TsNode | Self::Shell | Self::Python | Self::Ruby | Self::Perl => false,
        }
    }

    /// `playwright` only runs a file through this subcommand.
    pub(super) fn required_subcommand(self) -> Option<&'static str> {
        match self {
            Self::Playwright => Some("test"),
            _ => None,
        }
    }

    /// Shells also read `+` flags, such as `+e`.
    pub(super) fn is_flag(self, word: &str) -> bool {
        word.starts_with('-') || (self == Self::Shell && word.starts_with('+'))
    }

    /// Whether the flag turns the next words into code instead of a file.
    pub(super) fn is_inline(self, flag: &str) -> bool {
        match self {
            Self::Node | Self::Tsx | Self::TsNode | Self::Bun => evaluates_code(flag),
            // Shells cluster their short options, as in `-lc`.
            Self::Shell => shell_evaluates_code(flag),
            // `-m` names a module, so no file follows.
            Self::Python => matches!(flag, "-c" | "-m"),
            Self::Ruby => flag == "-e",
            Self::Perl => matches!(flag, "-e" | "-E"),
            Self::Nodemon | Self::Deno | Self::TestRunner | Self::Playwright => false,
        }
    }

    pub(super) fn takes_value(self, flag: &str) -> bool {
        if self == Self::Nodemon && NODEMON_VAL_FLAGS.contains(&flag) {
            return true;
        }
        match self {
            Self::Node | Self::Nodemon => NODE_VAL_FLAGS,
            Self::Tsx => TSX_VAL_FLAGS,
            Self::TsNode => TS_NODE_VAL_FLAGS,
            Self::Bun => BUN_VAL_FLAGS,
            Self::Shell => SHELL_VAL_FLAGS,
            Self::Deno => DENO_VAL_FLAGS,
            Self::TestRunner | Self::Playwright => TEST_VAL_FLAGS,
            Self::Python => PYTHON_VAL_FLAGS,
            Self::Ruby => RUBY_VAL_FLAGS,
            Self::Perl => PERL_VAL_FLAGS,
        }
        .contains(&flag)
    }

    /// Whether the flag's value is a file the launch also loads.
    pub(super) fn loads(self, flag: &str) -> bool {
        // Bun's own preload flag counts in every launch.
        let module = MODULE_FLAGS.contains(&flag) || flag == "--preload";
        match self {
            Self::Shell | Self::Python | Self::Perl => false,
            Self::Deno => DENO_MODULE_FLAGS.contains(&flag),
            Self::Ruby => flag == "-r",
            // A config file is loaded and run like a module.
            Self::TestRunner | Self::Playwright | Self::Bun => {
                CONFIG_FLAGS.contains(&flag) || module
            }
            Self::Node | Self::Tsx | Self::TsNode | Self::Nodemon => module,
        }
    }
}
