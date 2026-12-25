//! Comparison table of `main` vs branch results across every reviewed form.
//! Invariant: a launch that `main` linked never silently loses its link (it
//! either links a script or reports `unreadable-launch-folder`).

use super::{argv_launch, Element, Launch, Unreadable};

pub(super) fn is_file(token: &str) -> bool {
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

#[derive(Clone, Copy)]
pub(super) enum Expected {
    Script(&'static str),
    Unreadable(&'static str),
}

pub(super) fn assert_row(
    label: &str,
    main_link: Option<&str>,
    expected: Expected,
    actual: &Launch,
) {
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

pub(super) fn words(list: &[Option<&str>]) -> Vec<Element> {
    list.iter()
        .map(|item| match item {
            Some(word) => Element::Word((*word).to_string()),
            None => Element::Unknown,
        })
        .collect()
}

pub(super) type ArrayCase<'a> = (&'a str, &'a [Option<&'a str>], Option<&'a str>, Expected);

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
}
