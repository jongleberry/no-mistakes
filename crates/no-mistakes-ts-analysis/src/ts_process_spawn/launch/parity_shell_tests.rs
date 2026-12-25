//! Comparison table of `main` vs branch results for command-string launches.

use super::parity_tests::{assert_row, is_file, words, ArrayCase, Expected};
use super::{argv_launch, shell_launch, Launch, ShellWords, Unreadable};
use std::collections::BTreeSet;

fn loaded(launch: &Launch) -> BTreeSet<&str> {
    launch.loaded.iter().map(String::as_str).collect()
}

#[test]
fn shell_launches_keep_links_or_report_unreadable_folder() {
    use Expected::{Script, Unreadable as Unread};
    let cases: &[(&str, Option<&str>, Expected)] = &[
        (
            "timeout  node --env-file .env server.mjs",
            Some("server.mjs"),
            Script("server.mjs"),
        ),
        (
            "nice -n  node --env-file .env server.mjs",
            Some("server.mjs"),
            Script("server.mjs"),
        ),
        (
            "dotenv -e  node --require ./register.cjs server.mjs",
            Some("server.mjs"),
            Script("server.mjs"),
        ),
        (
            "timeout -s  node --require ./register.cjs server.mjs",
            Some("server.mjs"),
            Script("server.mjs"),
        ),
        (
            "time -o  node --require ./register.cjs server.mjs",
            Some("server.mjs"),
            Script("server.mjs"),
        ),
        (
            "concurrently \"cross-env PORT=1 pnpm -C app dev\" \"node server.mjs --port 3000\"",
            Some("server.mjs"),
            Script("server.mjs"),
        ),
        (
            "MSG=\"hello world\" pnpm -C app exec node server.mjs",
            Some("server.mjs"),
            Script("app/server.mjs"),
        ),
        (
            "cross-env MSG=\"hello world\" pnpm -C app exec node server.mjs",
            Some("server.mjs"),
            Script("app/server.mjs"),
        ),
        (
            "echo ok && (env -C app node server.mjs; echo done)",
            Some("server.mjs"),
            Script("app/server.mjs"),
        ),
        (
            "cd packages/api && node server.mjs",
            None,
            Unread("server.mjs"),
        ),
        (
            "cd other && node server.mjs",
            Some("server.mjs"),
            Unread("server.mjs"),
        ),
        (
            "cd \"$ROOT/app\" && node server.mjs",
            None,
            Unread("server.mjs"),
        ),
        (
            "pushd other && node server.mjs",
            Some("server.mjs"),
            Unread("server.mjs"),
        ),
        (
            "cd packages/api && env -C app node server.mjs",
            None,
            Unread("server.mjs"),
        ),
        (
            "(cd other && env -C app node server.mjs)",
            Some("server.mjs"),
            Unread("server.mjs"),
        ),
        (
            "if true; then cd other; env -C app node server.mjs; fi",
            Some("server.mjs"),
            Unread("server.mjs"),
        ),
        (
            "echo \"$(cd app && node x.mjs)\"",
            Some("x.mjs"),
            Unread("x.mjs"),
        ),
    ];
    for &(command, main_link, expected) in cases {
        let actual = shell_launch(ShellWords::of(command), &is_file);
        assert_row(command, main_link, expected, &actual);
    }
    let preload = shell_launch(
        ShellWords::of("dotenv -e  node --require ./register.cjs server.mjs"),
        &is_file,
    );
    assert!(loaded(&preload).contains("./register.cjs"));
}

#[test]
fn quiet_array_launches_keep_literal_quotes_and_scripts() {
    use Expected::Script;
    let quiet_cases: &[ArrayCase<'_>] = &[
        (
            "spawn env MSG=it's node server.mjs",
            &[
                Some("env"),
                Some("MSG=it's"),
                Some("node"),
                Some("server.mjs"),
            ],
            Some("server.mjs"),
            Script("server.mjs"),
        ),
        (
            "spawn cross-env MSG=it's node server.mjs",
            &[
                Some("cross-env"),
                Some("MSG=it's"),
                Some("node"),
                Some("server.mjs"),
            ],
            None,
            Script("server.mjs"),
        ),
        (
            "spawn timeout 10 ./x.sh",
            &[Some("timeout"), Some("10"), Some("./x.sh")],
            None,
            Script("./x.sh"),
        ),
    ];
    for &(label, raw, main_link, expected) in quiet_cases {
        let actual = argv_launch(&words(raw), Unreadable::Quiet, &is_file);
        assert_row(label, main_link, expected, &actual);
    }
}
