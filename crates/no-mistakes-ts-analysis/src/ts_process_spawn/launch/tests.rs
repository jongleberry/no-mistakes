//! Tables over the launch readers: an argument array and a command string of the
//! same words link the same files, and a folder ends with its command.

use super::super::runtime::{BUN_VAL_FLAGS, NODEMON_VAL_FLAGS, TEST_VAL_FLAGS};
use super::{argv_launch, shell_launch, Element, Launch, ShellWords, Unreadable};
use no_mistakes_ts_facts::runtime_flags as flags;
use std::collections::BTreeSet;

const SCRIPT: &str = "x.ts";
const VALUES: &[&str] = &["value", "./value.mjs", ".env", "app.env", "deno.json"];
const DENO: &[&[&str]] = &[
    flags::DENO_VAL_FLAGS,
    flags::DENO_MODULE_FLAGS,
    &["--env-file", "--env"],
];

/// Each program with the flag lists its runtime reads.
fn programs() -> Vec<(&'static str, Vec<&'static [&'static str]>)> {
    let node: Vec<&[&str]> = vec![
        flags::NODE_VAL_FLAGS,
        flags::NODE_INLINE_FLAGS,
        flags::MODULE_FLAGS,
    ];
    vec![
        ("node", node.clone()),
        ("nodemon", [node, vec![NODEMON_VAL_FLAGS]].concat()),
        ("tsx", vec![flags::TSX_VAL_FLAGS, flags::TSX_INLINE_FLAGS]),
        (
            "ts-node",
            vec![flags::TS_NODE_VAL_FLAGS, flags::TSX_INLINE_FLAGS],
        ),
        ("bun", vec![BUN_VAL_FLAGS, flags::TSX_INLINE_FLAGS]),
        ("bun run", vec![BUN_VAL_FLAGS]),
        ("bash", vec![flags::SHELL_VAL_FLAGS]),
        ("deno run", DENO.to_vec()),
        ("deno test", DENO.to_vec()),
        ("deno install", DENO.to_vec()),
        ("vitest run", vec![TEST_VAL_FLAGS]),
        ("playwright test", vec![TEST_VAL_FLAGS]),
        ("python", vec![flags::PYTHON_VAL_FLAGS, &["-c", "-m"]]),
        ("ruby", vec![flags::RUBY_VAL_FLAGS, &["-e"]]),
        ("perl", vec![flags::PERL_VAL_FLAGS, &["-e", "-E"]]),
    ]
}

fn files(launch: &Launch) -> BTreeSet<&str> {
    let named = launch.script.iter().chain(&launch.loaded);
    named.map(String::as_str).collect()
}

#[test]
fn a_command_string_links_what_the_same_argument_array_links() {
    // `value` is no file: a flag's plain value rarely names one.
    let is_file = |token: &str| token == SCRIPT || (token != "value" && VALUES.contains(&token));
    let mut differences = Vec::new();
    for (program, lists) in programs() {
        for flag in lists.concat() {
            for value in VALUES {
                // `-f` takes no value here, so `value` would be the script.
                if program == "deno install" && flag == "-f" && *value == "value" {
                    continue;
                }
                for command in [
                    format!("{program} {flag} {value} {SCRIPT}"),
                    format!("{program} {flag}={value} {SCRIPT}"),
                    format!("{program} {flag} {SCRIPT}"),
                ] {
                    let elements: Vec<_> = command
                        .split(' ')
                        .map(|word| Element::Word(word.to_string()))
                        .collect();
                    let array = argv_launch(&elements, Unreadable::Quiet, &is_file);
                    let string = shell_launch(ShellWords::of(&command), &is_file);
                    if files(&array) != files(&string) {
                        differences.push(format!(
                            "{command}: array {:?}, string {:?}",
                            files(&array),
                            files(&string)
                        ));
                    }
                }
            }
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

/// Each runner and runtime that has a folder flag, with a command that names no
/// file.
const FOLDER_COMMANDS: &[(&str, &str, &str)] = &[
    ("uv run", "--directory", "pytest"),
    ("env", "-C", "make"),
    ("env", "--chdir", "make"),
    ("pnpm", "-C", "run build"),
    ("pnpm", "--dir", "run build"),
    ("yarn", "--cwd", "build"),
    ("bunx", "--cwd", "tsc"),
    ("bun x", "--cwd", "tsc"),
    ("bun", "--cwd", "run build"),
];
const OPERATORS: &[&str] = &[
    " && ",
    " || ",
    "; ",
    " ; ",
    " | ",
    " & ",
    "\n",
    "&&",
    ";",
    " 2>&1 && ",
];
/// Folders written so that one is read and two are not.
const FOLDERS: &[&str] = &["app", "$DIR", "$(cd x && pwd)", "\"`pwd; true`\""];

#[test]
fn a_folder_flag_ends_at_every_shell_operator() {
    let is_file = |_: &str| false;
    for (program, flag, first) in FOLDER_COMMANDS {
        for folder in FOLDERS {
            for named in [format!("{flag} {folder}"), format!("{flag}={folder}")] {
                for operator in OPERATORS {
                    let command = format!("{program} {named} {first}{operator}node second.mjs");
                    let launch = shell_launch(ShellWords::of(&command), &is_file);
                    assert_eq!(launch.script.as_deref(), Some("second.mjs"), "{command:?}");
                    assert!(launch.unreadable.is_empty(), "{command:?}");
                }
            }
        }
        // Before the operator the folder still holds.
        let command = format!("{program} {flag} app node first.mjs && node second.mjs");
        let launch = shell_launch(ShellWords::of(&command), &is_file);
        assert_eq!(
            launch.script.as_deref(),
            Some("app/first.mjs"),
            "{command:?}"
        );
    }
}

#[test]
fn nothing_is_carried_past_an_operator() {
    let is_file = |_: &str| false;
    // A leading newline ends no command, so the runner's flags are still read.
    let launch = shell_launch(ShellWords::of("\n  pnpm -C app exec node x.mjs"), &is_file);
    assert_eq!(launch.script.as_deref(), Some("app/x.mjs"));
    // `--cwd` of the program after a Bun one is not Bun's.
    let command = "bun run build && mytool --cwd app node x.mjs";
    let launch = shell_launch(ShellWords::of(command), &is_file);
    assert_eq!(launch.script.as_deref(), Some("x.mjs"));
}

#[test]
fn the_commands_inside_a_substitution_are_still_read() {
    let is_file = |_: &str| false;
    for command in [
        "echo $(node x.mjs --flag)",
        "echo \"$(cd app && node x.mjs)\"",
        "out=`node x.mjs --flag`; echo $out",
        "echo $(printf ')' && node x.mjs)",
        "echo $( (cd app); node x.mjs )",
    ] {
        let launch = shell_launch(ShellWords::of(command), &is_file);
        assert_eq!(launch.script.as_deref(), Some("x.mjs"), "{command:?}");
    }
}

#[test]
fn a_substitution_keeps_its_script_beside_the_outer_one() {
    let is_file = |_: &str| false;
    for outer in ["node build.mjs", "node -e '1'", "node -p 1 build.mjs"] {
        let command = format!("VERSION=$(node version.mjs --short) && {outer}");
        let launch = shell_launch(ShellWords::of(&command), &is_file);
        assert!(files(&launch).contains("version.mjs"), "{command:?}");
    }
    let launch = shell_launch(
        ShellWords::of("echo $(node a.mjs) `node b.mjs` && node c.mjs"),
        &is_file,
    );
    assert_eq!(files(&launch), BTreeSet::from(["a.mjs", "b.mjs", "c.mjs"]));
}

#[test]
fn a_value_stays_one_word_inside_a_substitution() {
    let is_file = |_: &str| false;
    let mut words = ShellWords::default();
    words.authored("echo $(node ");
    words.value("./a b;c.mjs");
    words.authored(" --flag)");
    let launch = shell_launch(words.finish(), &is_file);
    assert_eq!(launch.script.as_deref(), Some("./a b;c.mjs"));
}

#[test]
fn a_bare_script_under_an_unreadable_folder_is_named() {
    let elements: Vec<_> = ["env", "-C", "$DIR", "bash", "setup"]
        .map(|word| Element::Word(word.to_string()))
        .into();
    let launch = argv_launch(&elements, Unreadable::Quiet, &|_| false);
    assert_eq!(launch.unreadable, ["setup"]);
}

#[test]
fn quoted_and_escaped_operators_do_not_end_a_command() {
    let is_file = |_: &str| false;
    for argument in ["'a;b'", "\"a && b\"", "a\\;b", "\"a\\\"|b\""] {
        let command = format!("pnpm -C app exec node --title={argument} x.mjs");
        let launch = shell_launch(ShellWords::of(&command), &is_file);
        assert_eq!(launch.script.as_deref(), Some("app/x.mjs"), "{command:?}");
    }
    let command = "pnpm -C app \\\n  exec node x.mjs";
    let launch = shell_launch(ShellWords::of(command), &is_file);
    assert_eq!(launch.script.as_deref(), Some("app/x.mjs"));
}

#[test]
fn deno_install_forces_without_taking_the_script() {
    let is_file = |token: &str| token == "./cli.ts";
    let command = "deno install -g -f ./cli.ts";
    let elements: Vec<_> = command
        .split(' ')
        .map(|word| Element::Word(word.to_string()))
        .collect();
    let array = argv_launch(&elements, Unreadable::Quiet, &is_file);
    let string = shell_launch(ShellWords::of(command), &is_file);
    assert_eq!(files(&array), files(&string));
    assert_eq!(array.script.as_deref(), Some("./cli.ts"));
}

#[test]
fn wrappers_and_later_commands_apply_folder_flags_and_report_unreadable() {
    let is_file = |token: &str| matches!(token, "server.mjs" | "app/server.mjs" | ".env");
    let cases = [
        (
            "cross-env A=1 pnpm -C app exec node server.mjs",
            "cross-env A=1 pnpm -C $DIR exec node server.mjs",
        ),
        (
            "dotenv -- pnpm -C app exec node server.mjs",
            "dotenv -- pnpm -C $DIR exec node server.mjs",
        ),
        (
            "dotenv -e .env -- pnpm -C app exec node server.mjs",
            "dotenv -e .env -- pnpm -C $DIR exec node server.mjs",
        ),
        (
            "env A=1 pnpm -C app exec node server.mjs",
            "env A=1 pnpm -C $DIR exec node server.mjs",
        ),
        (
            "npx pnpm -C app exec node server.mjs",
            "npx pnpm -C $DIR exec node server.mjs",
        ),
        (
            "nice -n 10 pnpm -C app exec node server.mjs",
            "nice -n 10 pnpm -C $DIR exec node server.mjs",
        ),
        (
            "time -p pnpm -C app exec node server.mjs",
            "time -p pnpm -C $DIR exec node server.mjs",
        ),
        (
            "timeout 10 pnpm -C app exec node server.mjs",
            "timeout 0.5s pnpm -C $DIR exec node server.mjs",
        ),
        (
            "time nice -n 10 cross-env A=1 dotenv -e .env -- pnpm -C app exec node server.mjs",
            "time nice -n 10 cross-env A=1 dotenv -e .env -- pnpm -C $DIR exec node server.mjs",
        ),
        (
            "doppler run -- pnpm -C app exec node server.mjs",
            "doppler run -- pnpm -C $DIR exec node server.mjs",
        ),
        (
            "cd other && env -C app node server.mjs",
            "cd other && env -C $DIR node server.mjs",
        ),
        (
            "echo ok && cross-env A=1 pnpm -C app exec node server.mjs",
            "echo ok && cross-env A=1 pnpm -C $DIR exec node server.mjs",
        ),
    ];
    for (readable, unreadable) in cases {
        let moved = shell_launch(ShellWords::of(readable), &is_file);
        assert_eq!(
            moved.script.as_deref(),
            Some("app/server.mjs"),
            "{readable}"
        );
        assert!(moved.unreadable.is_empty(), "{readable}");

        let blocked = shell_launch(ShellWords::of(unreadable), &is_file);
        assert_eq!(blocked.script, None, "{unreadable}");
        assert_eq!(blocked.unreadable, ["server.mjs"], "{unreadable}");

        // Without shell operators, Bun.spawn arrays and command strings agree.
        if !readable.contains("&&") {
            let elements: Vec<_> = readable
                .split(' ')
                .map(|w| Element::Word(w.to_string()))
                .collect();
            let array = argv_launch(&elements, Unreadable::KeepLink, &is_file);
            assert_eq!(
                array.script.as_deref(),
                Some("app/server.mjs"),
                "{readable}"
            );
        }
    }
}
