//! Table of array launch forms: runtime-named flag values, unlisted wrappers,
//! path-valued flags and literal quotes never steal or drop the launched script.

use super::{argv_launch, Element, Launch, Unreadable};

pub(super) fn is_file(token: &str) -> bool {
    matches!(
        token,
        "build.ts"
            | "x.ts"
            | "x.mjs"
            | "./x.sh"
            | "server.mjs"
            | "./server.mjs"
            | "app/server.mjs"
            | "packages/api/server.mjs"
            | "dist/out.js"
            | "config/env"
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
    Silent,
}

pub(super) fn assert_row(label: &str, expected: Expected, actual: &Launch) {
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
        Expected::Silent => {
            assert_eq!(actual.script, None, "{label}");
            assert!(
                actual.unreadable.is_empty(),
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

pub(super) type ArrayCase<'a> = (&'a str, &'a [Option<&'a str>], Expected);

#[test]
fn array_launches_keep_the_script_behind_flags_and_wrappers() {
    use Expected::Script;
    let keep_cases: &[ArrayCase<'_>] = &[
        (
            "Bun.spawn [bunExe(), --watch, build.ts, --target, node]",
            &[
                None,
                Some("--watch"),
                Some("build.ts"),
                Some("--target"),
                Some("node"),
            ],
            Script("build.ts"),
        ),
        (
            "Bun.spawn [bunExe(), --watch, build.ts, --target, node, --outfile, dist/out.js]",
            &[
                None,
                Some("--watch"),
                Some("build.ts"),
                Some("--target"),
                Some("node"),
                Some("--outfile"),
                Some("dist/out.js"),
            ],
            Script("build.ts"),
        ),
        (
            "Bun.spawn [flock, /tmp/build.lock, node, x.ts]",
            &[
                Some("flock"),
                Some("/tmp/build.lock"),
                Some("node"),
                Some("x.ts"),
            ],
            Script("x.ts"),
        ),
        (
            "Bun.spawn [c8, --all, node, x.ts]",
            &[Some("c8"), Some("--all"), Some("node"), Some("x.ts")],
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
            Script("x.ts"),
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
            Script("x.ts"),
        ),
    ];
    for &(label, raw, expected) in keep_cases {
        let actual = argv_launch(&words(raw), Unreadable::KeepLink, &is_file);
        assert_row(label, expected, &actual);
    }
}
