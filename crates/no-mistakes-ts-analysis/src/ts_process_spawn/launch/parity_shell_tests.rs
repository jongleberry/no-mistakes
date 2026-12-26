//! Table of command-string and quiet-array launch forms: `cd`/`pushd` is scoped
//! to its enclosing `(...)` group and reports only launchable scripts, dropped
//! wrapper values keep the runtime, and array arguments are literal.

use super::parity_tests::{assert_row, is_file, words, ArrayCase, Expected};
use super::{argv_launch, shell_launch, Launch, ShellWords, Unreadable};
use std::collections::BTreeSet;

fn loaded(launch: &Launch) -> BTreeSet<&str> {
    launch.loaded.iter().map(String::as_str).collect()
}

#[test]
fn shell_launches_scope_cd_to_groups_and_keep_wrapped_scripts() {
    use Expected::{Script, Silent, Unreadable as Unread};
    let cases: &[(&str, Expected)] = &[
        (
            "dotenv -e  node --require ./register.cjs server.mjs",
            Script("server.mjs"),
        ),
        (
            "timeout -s  node --require ./register.cjs server.mjs",
            Script("server.mjs"),
        ),
        (
            "time -o  node --require ./register.cjs server.mjs",
            Script("server.mjs"),
        ),
        (
            "echo ok && (env -C app node server.mjs; echo done)",
            Script("app/server.mjs"),
        ),
        (
            "(npm ci && cd web && npm run build) && node server.mjs",
            Script("server.mjs"),
        ),
        (
            "(cd web && (npx tsc) && node server.mjs)",
            Unread("server.mjs"),
        ),
        (
            "(cd web && export V=$(date) && node server.mjs)",
            Unread("server.mjs"),
        ),
        ("(cd app && node server.mjs)", Unread("server.mjs")),
        ("(cd app && node server.mjs --port 3)", Unread("server.mjs")),
        ("( cd app && node server.mjs )", Unread("server.mjs")),
        ("(node server.mjs)", Script("server.mjs")),
        ("cd app && echo $(node server.mjs)", Script("server.mjs")),
        (
            "echo \":)\" && cd app && node server.mjs",
            Unread("server.mjs"),
        ),
        ("cd web && eslint .", Silent),
        ("cd web && eslint --ext .ts .", Silent),
        ("cd web && eslint --ext .js,.jsx .", Silent),
        ("cd web && rm -rf ./dist", Silent),
        ("cd web && cat package.json", Silent),
        ("cd infra && sudo /usr/bin/docker compose up -d", Silent),
        ("cd web && ./start", Unread("./start")),
        ("cd app && exec ./start", Unread("./start")),
        ("cd app && (exec ./start)", Unread("./start")),
        ("cd app && ( ./start )", Unread("./start")),
        ("cd app && (./start)", Unread("./start")),
        (
            "FOO=\"a b\" cd app && node server.mjs",
            Unread("server.mjs"),
        ),
        (
            "(FOO=\"a b\" cd app && node server.mjs)",
            Unread("server.mjs"),
        ),
        (
            "(FOO=\"a b\" cd app) && node server.mjs",
            Script("server.mjs"),
        ),
        ("cd app && nohup ./start", Unread("./start")),
        ("cd app && sudo ./start", Unread("./start")),
        ("cd app && { ./start; }", Unread("./start")),
        ("cd app && exec /sbin/tini -- node c.mjs", Unread("c.mjs")),
        (
            "cd app && sudo /usr/bin/install -d /data && node i.mjs",
            Unread("i.mjs"),
        ),
        (
            "cd app && sudo mkdir -p ./data && node k.mjs",
            Unread("k.mjs"),
        ),
        (
            "xvfb-run pnpm -C app exec node server.mjs",
            Script("app/server.mjs"),
        ),
        ("cd packages/api && node server.mjs", Unread("server.mjs")),
        ("cd other && node server.mjs", Unread("server.mjs")),
        ("cd \"$ROOT/app\" && node server.mjs", Unread("server.mjs")),
        ("pushd other && node server.mjs", Unread("server.mjs")),
    ];
    for &(command, expected) in cases {
        let actual = shell_launch(ShellWords::of(command), &is_file);
        assert_row(command, expected, &actual);
    }
    let preload = shell_launch(
        ShellWords::of("dotenv -e  node --require ./register.cjs server.mjs"),
        &is_file,
    );
    assert!(loaded(&preload).contains("./register.cjs"));

    for (command, expected) in [
        (
            "cd app && sudo ./setup && node a.mjs",
            &["./setup", "a.mjs"][..],
        ),
        (
            "cd app && { ./prepare && node b.mjs; }",
            &["./prepare", "b.mjs"][..],
        ),
        (
            "cd app && nohup ./daemon & node h.mjs",
            &["./daemon", "h.mjs"][..],
        ),
        (
            "cd app && exec ./node_modules/.bin/dotenvx run -- node server.mjs",
            &["./node_modules/.bin/dotenvx", "server.mjs"][..],
        ),
        ("cd app && ./setup && node f.mjs", &["./setup", "f.mjs"][..]),
    ] {
        let actual = shell_launch(ShellWords::of(command), &is_file);
        assert_eq!(actual.script, None, "{command}");
        assert_eq!(actual.unreadable, expected, "{command}");
    }
}

#[test]
fn quiet_array_launches_keep_literal_quotes_paths_and_env_after_dashdash() {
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
            Script("server.mjs"),
        ),
        (
            "spawn dotenv -e config/env -- node server.mjs",
            &[
                Some("dotenv"),
                Some("-e"),
                Some("config/env"),
                Some("--"),
                Some("node"),
                Some("server.mjs"),
            ],
            Script("server.mjs"),
        ),
        (
            "spawn env -- A=1 node x.mjs",
            &[
                Some("env"),
                Some("--"),
                Some("A=1"),
                Some("node"),
                Some("x.mjs"),
            ],
            Script("x.mjs"),
        ),
    ];
    for &(label, raw, expected) in quiet_cases {
        let actual = argv_launch(&words(raw), Unreadable::Quiet, &is_file);
        assert_row(label, expected, &actual);
    }
}
