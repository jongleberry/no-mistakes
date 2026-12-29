//! Every command with a JSON format prints JSON on a project with nothing to
//! report. The command rows come from the binary's own `--help` tree: a leaf
//! that accepts a JSON switch and is neither in `ARGUMENTS` nor in `EXCLUDED`
//! fails the test, so a new JSON command cannot be left out without a failure.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::git_tracked_rule::{git, materialize_tracked};

/// Arguments each JSON command needs beyond its JSON switch, keyed by the
/// command path as the `--help` tree names it.
const ARGUMENTS: &[(&str, &str)] = &[
    ("call-sites", "src/lonely.ts lonely"),
    ("changes diff", "--base-root . --head-root ."),
    ("check", ""),
    ("ci env", "QUIET"),
    ("ci impact", "src/lonely.ts"),
    ("ci topology", ""),
    ("data-pw", "quiet --attribute data-pw"),
    ("dead-exports", "src/lonely.ts"),
    ("dependencies", "src/lonely.ts"),
    ("dependents", "src/lonely.ts"),
    ("dynamodb analyze", ""),
    ("dynamodb budgets", "--metrics metrics.json"),
    (
        "effects",
        "cache --entry src/lonely.ts --config effects.yml",
    ),
    ("exports-of", "src/lonely.ts"),
    ("fetches", ""),
    ("flow", "src/lonely.ts"),
    ("impacted-checks", "src/lonely.ts"),
    ("import-usages", ""),
    ("importers", "src/lonely.ts"),
    ("infra outputs", "infra"),
    ("infra resource-refs", "null_resource.quiet"),
    ("infra test-for", "infra/main.tf"),
    ("lock status", ""),
    ("lockfile diff", "--base HEAD"),
    ("playwright check", ""),
    ("playwright edges", ""),
    ("playwright related", "src/lonely.ts"),
    ("playwright tests", ""),
    ("queues check", ""),
    ("queues edges", ""),
    ("queues related", "src/lonely.ts"),
    ("react analyze", "src/badge.tsx"),
    ("react check", "src/badge.tsx"),
    ("react usages", "src/badge.tsx"),
    ("registry-extension", "src/lonely.ts"),
    ("related", "src/lonely.ts"),
    ("resolve-check", "src/lonely.ts"),
    ("rsc-callers", "src/badge.tsx"),
    ("server contracts", ""),
    ("server edges", ""),
    ("server related", "src/lonely.ts"),
    ("server routes", ""),
    ("skill", ""),
    (
        "sql-relations",
        "--sql-tag sql-template-strings#default src/lonely.ts",
    ),
    (
        "static-call-properties",
        "--callee track --property name src/lonely.ts",
    ),
    ("string-literals", "src/lonely.ts"),
    ("swift importers", "Sources/Quiet/Quiet.swift"),
    ("swift test-targets", "Sources/Quiet/Quiet.swift"),
    ("symbols", "src/lonely.ts"),
    (
        "tests audit",
        "--plan audit-plan.json --observations audit-observations.json",
    ),
    ("tests graph", "empty-plan.json"),
    ("tests impact", "src/lonely.ts"),
    ("tests plan", "--changed-file src/lonely.ts"),
    ("tests targets", "vitest src/lonely.ts"),
    ("tests why", "src/lonely.ts --changed src/badge.tsx"),
];

/// JSON commands that cannot run against the fixture, each with its reason.
/// `postgres lock-inventory` is not here: it has no JSON switch, like
/// `config resolve`, and it needs a configured rule to run.
const EXCLUDED: &[(&str, &str)] = &[("postgres catalog", "needs a live database")];

fn tables() -> (
    BTreeMap<&'static str, &'static str>,
    BTreeMap<&'static str, &'static str>,
) {
    (
        ARGUMENTS.iter().copied().collect(),
        EXCLUDED.iter().copied().collect(),
    )
}

fn binary(args: &[&str], cwd: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("no-mistakes should run")
}

fn committed(folder: &str) -> tempfile::TempDir {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/cli-json-empty")
        .join(folder);
    let project = materialize_tracked(&source);
    let identity = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
    let commit = ["-c", "commit.gpgsign=false", "commit", "-qm", "base"];
    git(project.path(), &[&identity[..], &commit[..]].concat());
    project
}

/// The subcommand names of one help page: the bare words of its `Commands:`
/// section, without the `help` pseudo-command.
fn child_names(help: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut section = false;
    for line in help.lines() {
        if line.trim() == "Commands:" {
            section = true;
            continue;
        }
        if !section {
            continue;
        }
        if line.trim().is_empty() {
            break;
        }
        let word = line.split_whitespace().next().unwrap_or("");
        if !word.is_empty()
            && word.chars().all(|c| c.is_ascii_lowercase() || c == '-')
            && word != "help"
        {
            names.push(word.to_owned());
        }
    }
    names
}

/// Every leaf command path of the binary's own `--help` tree.
fn leaf_commands(scratch: &Path) -> Vec<Vec<String>> {
    fn walk(path: &[&str], scratch: &Path, leaves: &mut Vec<Vec<String>>) {
        let mut args: Vec<&str> = path.to_vec();
        args.push("--help");
        let output = binary(&args, scratch);
        let help = String::from_utf8_lossy(&output.stdout);
        let children = child_names(&help);
        if children.is_empty() {
            leaves.push(path.iter().map(|part| (*part).to_owned()).collect());
            return;
        }
        for child in children {
            let mut deeper: Vec<String> = path.iter().map(|part| (*part).to_owned()).collect();
            deeper.push(child);
            let refs: Vec<&str> = deeper.iter().map(String::as_str).collect();
            walk(&refs, scratch, leaves);
        }
    }
    let mut leaves = Vec::new();
    walk(&[], scratch, &mut leaves);
    leaves
}

/// The JSON switch the leaf accepts, probing the binary itself: clap answers
/// an unknown switch with "unexpected argument" (or "invalid value"), so any
/// other answer means the switch is accepted. Commands without required arguments run for real;
/// against the empty fixture that is harmless.
fn json_switch(path: &[&str], scratch: &Path) -> Option<&'static str> {
    for (switch, value) in [("--format", Some("json")), ("--json", None)] {
        let mut args: Vec<&str> = path.to_vec();
        args.push(switch);
        if let Some(value) = value {
            args.push(value);
        }
        let output = binary(&args, scratch);
        let stderr = String::from_utf8_lossy(&output.stderr);
        if !stderr.contains("unexpected argument") && !stderr.contains("invalid value") {
            return Some(switch);
        }
    }
    None
}

/// Exit 1 is a finding (an unused export, an uncovered route); exit 2 is a
/// command that did not run.
fn assert_json(project: &Path, args: &[&str]) {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--timeout", "0", "--lock-timeout", "0"])
        .args(args)
        .current_dir(project)
        .output()
        .expect("no-mistakes should run");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        matches!(output.status.code(), Some(0 | 1)),
        "{args:?}: {stderr}"
    );
    let parsed = serde_json::from_slice::<serde_json::Value>(&output.stdout);
    assert!(parsed.is_ok(), "{args:?} printed no JSON: {stderr}");
}

#[test]
fn every_json_command_prints_json_with_nothing_to_report() {
    let project = committed("fixture");
    let (arguments, excluded) = tables();
    let mut covered = Vec::new();
    for leaf in leaf_commands(project.path()) {
        let key = leaf.join(" ");
        let Some(switch) = json_switch(
            &leaf.iter().map(String::as_str).collect::<Vec<_>>(),
            project.path(),
        ) else {
            continue;
        };
        covered.push(key.clone());
        if excluded.contains_key(key.as_str()) {
            continue;
        }
        let extra = arguments.get(key.as_str()).unwrap_or_else(|| {
            panic!("JSON command `{key}` is not covered: add it to ARGUMENTS or EXCLUDED")
        });
        let mut args: Vec<&str> = leaf.iter().map(String::as_str).collect();
        args.extend(extra.split_whitespace());
        if switch == "--json" {
            args.push("--json");
        } else {
            args.extend(["--format", "json"]);
        }
        assert_json(project.path(), &args);
    }
    for key in arguments.keys().chain(excluded.keys()) {
        assert!(
            covered.iter().any(|leaf| leaf == key),
            "table row `{key}` is not a JSON command of the binary any more"
        );
    }
    // `config resolve` and `ci topology-impact` print only JSON and have no
    // format option.
    assert_json(project.path(), &["config", "resolve"]);
    let workflows = committed("workflows");
    let impact = "ci topology-impact --base HEAD --head HEAD --entry-workflow";
    let mut args: Vec<&str> = impact.split_whitespace().collect();
    args.push(".github/workflows/ci.yml");
    assert_json(workflows.path(), &args);
}
