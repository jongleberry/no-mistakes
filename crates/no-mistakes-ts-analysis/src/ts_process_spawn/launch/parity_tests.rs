//! Comparison table of `main` vs branch results across every reviewed form.
//! Invariant: a launch that `main` linked never silently loses its link (it
//! either links a script or reports `unreadable-launch-folder`).

use super::{argv_launch, shell_launch, Element, Launch, ShellWords, Unreadable};
use std::collections::BTreeSet;

fn is_file(token: &str) -> bool {
    matches!(
        token,
        "build.ts"
            | "x.ts"
            | "./x.sh"
            | "server.mjs"
            | "./server.mjs"
            | "app/server.mjs"
            | "packages/api/server.mjs"
            | ".env"
            | "./c8.json"
            | "./register.cjs"
            | "./setup.cjs"
    )
}

fn loaded(launch: &Launch) -> BTreeSet<&str> {
    launch.loaded.iter().map(String::as_str).collect()
}

#[derive(Clone, Copy)]
enum Expected {
    Script(&'static str),
    Unreadable(&'static str),
}

fn assert_row(label: &str, main_link: Option<&str>, expected: Expected, actual: &Launch) {
    // Rule 1: a launch that `main` linked never silently loses its link.
    if main_link.is_some() {
        assert!(
            actual.script.is_some() || !actual.unreadable.is_empty(),
            "{label}: main linked {main_link:?}, branch returned nothing"
        );
    }
    match expected {
        Expected::Script(script) => {
            assert_eq!(actual.script.as_deref(), Some(script), "{label}");
            assert!(actual.unreadable.is_empty(), "{label}");
        }
        Expected::Unreadable(name) => {
            assert_eq!(actual.script, None, "{label}");
            assert_eq!(actual.unreadable.len(), 1, "{label}");
            assert!(
                actual.unreadable[0].starts_with(name),
                "{label}: {:?}",
                actual.unreadable
            );
        }
    }
}

fn words(list: &[Option<&str>]) -> Vec<Element> {
    list.iter()
        .map(|item| match item {
            Some(word) => Element::Word((*word).to_string()),
            None => Element::Unknown,
        })
        .collect()
}

type ArrayCase<'a> = (&'a str, &'a [Option<&'a str>], Option<&'a str>, Expected);

#[test]
fn array_launches_never_lose_a_main_link() {
    use Expected::Script;
    let keep_cases: &[ArrayCase<'_>] = &[
        (
            "Bun.spawn [bunExe(), build.ts, --target, node]",
            &[None, Some("build.ts"), Some("--target"), Some("node")],
            Some("build.ts"),
            Script("build.ts"),
        ),
        (
            "Bun.spawn [bunExe(), --watch, build.ts, --target, node]",
            &[
                None,
                Some("--watch"),
                Some("build.ts"),
                Some("--target"),
                Some("node"),
            ],
            Some("build.ts"),
            Script("build.ts"),
        ),
        (
            "Bun.spawn [bunExe(), build.ts, --target, bun]",
            &[None, Some("build.ts"), Some("--target"), Some("bun")],
            Some("build.ts"),
            Script("build.ts"),
        ),
        (
            "Bun.spawn [dotenvx, run, -f, .env, --, node, x.ts]",
            &[
                Some("dotenvx"),
                Some("run"),
                Some("-f"),
                Some(".env"),
                Some("--"),
                Some("node"),
                Some("x.ts"),
            ],
            Some("x.ts"),
            Script("x.ts"),
        ),
        (
            "Bun.spawn [c8, --reports-dir, ./coverage, node, x.ts]",
            &[
                Some("c8"),
                Some("--reports-dir"),
                Some("./coverage"),
                Some("node"),
                Some("x.ts"),
            ],
            Some("x.ts"),
            Script("x.ts"),
        ),
        (
            "Bun.spawn [c8, --config, ./c8.json, node, x.ts]",
            &[
                Some("c8"),
                Some("--config"),
                Some("./c8.json"),
                Some("node"),
                Some("x.ts"),
            ],
            Some("x.ts"),
            Script("x.ts"),
        ),
        (
            "Bun.spawn [cross-env, extra, pnpm, -C, app, exec, node, server.mjs]",
            &[
                Some("cross-env"),
                None,
                Some("pnpm"),
                Some("-C"),
                Some("app"),
                Some("exec"),
                Some("node"),
                Some("server.mjs"),
            ],
            Some("app/server.mjs"),
            Script("app/server.mjs"),
        ),
        (
            "Bun.spawn [dotenv, -c, -e, .env, --, node, server.mjs]",
            &[
                Some("dotenv"),
                Some("-c"),
                Some("-e"),
                Some(".env"),
                Some("--"),
                Some("node"),
                Some("server.mjs"),
            ],
            Some("server.mjs"),
            Script("server.mjs"),
        ),
    ];
    for &(label, raw, main_link, expected) in keep_cases {
        let actual = argv_launch(&words(raw), Unreadable::KeepLink, &is_file);
        assert_row(label, main_link, expected, &actual);
    }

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
