use no_mistakes_ts_facts::runtime_flags::{
    NODE_VAL_FLAGS, SHELL_VAL_FLAGS, TSX_INLINE_FLAGS, TSX_VAL_FLAGS, TS_NODE_VAL_FLAGS,
};

/// A program that runs the file it is given.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Runtime {
    Node,
    Tsx,
    TsNode,
    Bun,
    Shell,
    Deno,
    /// vitest, jest and mocha.
    TestRunner,
    Playwright,
}

const BUN_VAL_FLAGS: &[&str] = &[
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
];
const DENO_VAL_FLAGS: &[&str] = &["-c", "--config", "--import-map", "--env-file"];
const TEST_VAL_FLAGS: &[&str] = &["-c", "--config", "-r", "--require"];
/// Flags whose value names a module that the runtime loads and runs.
const MODULE_FLAGS: &[&str] = &[
    "-r",
    "--require",
    "--import",
    "--loader",
    "--experimental-loader",
    "--preload",
    "--test-reporter",
];
const CONFIG_FLAGS: &[&str] = &["-c", "--config"];

pub(super) fn basename(word: &str) -> &str {
    word.rsplit('/').next().unwrap_or(word)
}

pub(super) fn runtime(word: &str) -> Option<Runtime> {
    Some(match basename(word) {
        "node" => Runtime::Node,
        "tsx" => Runtime::Tsx,
        "ts-node" => Runtime::TsNode,
        "bun" => Runtime::Bun,
        "bash" | "sh" | "zsh" => Runtime::Shell,
        "deno" => Runtime::Deno,
        "vitest" | "jest" | "mocha" => Runtime::TestRunner,
        "playwright" => Runtime::Playwright,
        _ => return None,
    })
}

impl Runtime {
    pub(super) fn is_subcommand(self, name: &str, word: &str) -> bool {
        match self {
            Self::Bun => matches!(word, "run" | "test"),
            Self::Tsx => word == "watch",
            Self::Deno => word == "run",
            Self::TestRunner => name == "vitest" && matches!(word, "run" | "watch" | "related"),
            Self::Playwright => word == "test",
            Self::Node | Self::TsNode | Self::Shell => false,
        }
    }

    /// `deno` and `playwright` only run a file through this subcommand.
    pub(super) fn required_subcommand(self) -> Option<&'static str> {
        match self {
            Self::Deno => Some("run"),
            Self::Playwright => Some("test"),
            _ => None,
        }
    }

    /// Whether the flag turns the next words into code instead of a file.
    pub(super) fn is_inline(self, flag: &str) -> bool {
        match self {
            Self::Node | Self::Tsx | Self::TsNode | Self::Bun => {
                TSX_INLINE_FLAGS.contains(&flag) || flag == "-pe"
            }
            // Shells cluster their short options, as in `-lc`.
            Self::Shell => {
                flag == "--command" || (!flag.starts_with("--") && flag[1..].contains('c'))
            }
            Self::Deno | Self::TestRunner | Self::Playwright => false,
        }
    }

    pub(super) fn takes_value(self, flag: &str) -> bool {
        match self {
            Self::Node => NODE_VAL_FLAGS,
            Self::Tsx => TSX_VAL_FLAGS,
            Self::TsNode => TS_NODE_VAL_FLAGS,
            Self::Bun => BUN_VAL_FLAGS,
            Self::Shell => SHELL_VAL_FLAGS,
            Self::Deno => DENO_VAL_FLAGS,
            Self::TestRunner | Self::Playwright => TEST_VAL_FLAGS,
        }
        .contains(&flag)
    }

    /// Whether the flag's value is a file the launch also loads.
    pub(super) fn loads(self, flag: &str) -> bool {
        match self {
            Self::Shell | Self::Deno => false,
            // A config file is loaded and run like a module.
            Self::TestRunner | Self::Playwright | Self::Bun => {
                CONFIG_FLAGS.contains(&flag) || MODULE_FLAGS.contains(&flag)
            }
            Self::Node | Self::Tsx | Self::TsNode => MODULE_FLAGS.contains(&flag),
        }
    }
}
