// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

struct WriteCase {
    name: &'static str,
    write: &'static str,
    readable: bool,
}

const CASES: &[WriteCase] = &[
    WriteCase {
        name: "literal echo",
        write: "echo \"TAG=1\" >> \"$GITHUB_ENV\"",
        readable: true,
    },
    WriteCase {
        name: "date substitution",
        write: "echo \"TAG=$(date +%s)\" >> $GITHUB_ENV",
        readable: true,
    },
    WriteCase {
        name: "substring expansion",
        write: "echo \"TAG=${GITHUB_SHA::7}\" >> \"$GITHUB_ENV\"",
        readable: true,
    },
    WriteCase {
        name: "printf substitution",
        write: "printf 'TAG=%s\\n' \"$(date +%s)\" >> \"$GITHUB_ENV\"",
        readable: true,
    },
    WriteCase {
        name: "grouped heredoc",
        write: "{ echo \"NOTES<<EOF\"; cat notes.md; echo EOF; } >> \"$GITHUB_ENV\"",
        readable: true,
    },
    WriteCase {
        name: "cat file",
        write: "cat .env >> \"$GITHUB_ENV\"",
        readable: false,
    },
    WriteCase {
        name: "script output",
        write: "node scripts/env.js >> \"$GITHUB_ENV\"",
        readable: false,
    },
];

fn workflow(steps: &[&str]) -> String {
    let mut out = "on: push\njobs:\n  test:\n    steps:\n".to_owned();
    for step in steps {
        out.push_str("      - run: |\n");
        for line in step.lines() {
            out.push_str("          ");
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn built_and_used() -> (&'static str, &'static str) {
    (
        "docker build -t local.test/github-env:1 .",
        "docker run local.test/github-env:1",
    )
}

#[test]
fn writes_before_build_and_use_keep_the_same_daemon_exemption() {
    let (build, run) = built_and_used();
    for case in CASES {
        let source = workflow(&[case.write, build, run]);
        let diagnostics = scan(&source);
        assert_eq!(
            diagnostics.findings.len(),
            0,
            "{}: {:?}",
            case.name,
            diagnostics.findings
        );
    }
}

#[test]
fn writes_inside_the_build_step_do_not_change_that_steps_environment() {
    let (build, run) = built_and_used();
    for case in CASES {
        let same_step = format!("{}\n{}\n{}", case.write, build, run);
        let diagnostics = scan(&workflow(&[&same_step]));
        assert_eq!(
            diagnostics.findings.len(),
            0,
            "{}: {:?}",
            case.name,
            diagnostics.findings
        );
    }
}

#[test]
fn writes_between_build_and_use_invalidate_only_their_daemon_reachability() {
    let (build, run) = built_and_used();
    for case in CASES {
        let source = workflow(&[build, case.write, run]);
        let diagnostics = scan(&source);
        if case.readable {
            assert_eq!(
                diagnostics.findings.len(),
                0,
                "{}: {:?}",
                case.name,
                diagnostics.findings
            );
        } else {
            assert_eq!(
                diagnostics.findings.len(),
                1,
                "{}: {:?}",
                case.name,
                diagnostics.findings
            );
            assert_eq!(
                diagnostics.findings[0].target.as_deref(),
                Some("unanalyzable"),
                "{}",
                case.name
            );
        }
    }
}

#[test]
fn readable_dynamic_writes_invalidate_their_written_name() {
    for case in CASES.iter().filter(|case| case.readable) {
        let name = if case.write.contains("NOTES<<") {
            "NOTES"
        } else {
            "TAG"
        };
        let run = format!("docker run \"${name}\"");
        let source = workflow(&[case.write, &run]).replace(
            "on: push\n",
            &format!("on: push\nenv:\n  {name}: ghcr.io/acme/inherited:1\n"),
        );
        let diagnostics = scan(&source);
        assert_eq!(
            diagnostics.findings.len(),
            1,
            "{}: {:?}",
            case.name,
            diagnostics.findings
        );
        assert_eq!(
            diagnostics.findings[0].target.as_deref(),
            Some("unanalyzable"),
            "{}",
            case.name
        );
    }
}

#[test]
fn never_built_images_are_still_reported_after_environment_writes() {
    for case in CASES {
        let source = workflow(&[case.write, "docker run redis:never-built"]);
        let diagnostics = scan(&source);
        assert_eq!(
            diagnostics.findings.len(),
            1,
            "{}: {:?}",
            case.name,
            diagnostics.findings
        );
        assert_eq!(
            diagnostics.findings[0].target.as_deref(),
            Some("redis:never-built"),
            "{}",
            case.name
        );
    }
}

#[test]
fn readable_docker_target_writes_keep_step_pairs_on_one_opaque_daemon() {
    let (build, run) = built_and_used();
    let write = "echo \"DOCKER_HOST=tcp://daemon.invalid:2375\" >> \"$GITHUB_ENV\"";
    let diagnostics = scan(&workflow(&[write, build, run]));
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);

    let diagnostics = scan(&workflow(&[build, write, run]));
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}
