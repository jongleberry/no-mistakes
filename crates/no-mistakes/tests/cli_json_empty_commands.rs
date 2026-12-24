//! Every command with a JSON format prints JSON on a project with nothing to
//! report. Not here: `postgres catalog`, which needs a live database, and
//! `postgres lock-inventory`, which needs a configured rule.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::git_tracked_rule::{git, materialize_tracked};

/// Each row gets `--format json` unless it names its own JSON switch.
const COMMANDS: &[&str] = &[
    "dependencies src/lonely.ts",
    "dependents src/lonely.ts",
    "related src/lonely.ts",
    "symbols src/lonely.ts",
    "import-usages",
    "importers src/lonely.ts",
    "exports-of src/lonely.ts",
    "dead-exports src/lonely.ts",
    "call-sites src/lonely.ts lonely",
    "string-literals src/lonely.ts",
    "sql-relations --sql-tag sql-template-strings#default src/lonely.ts",
    "static-call-properties --callee track --property name src/lonely.ts",
    "resolve-check src/lonely.ts",
    "fetches",
    "flow src/lonely.ts",
    "playwright check --json",
    "playwright edges --json",
    "playwright related src/lonely.ts --json",
    "playwright tests --json",
    "react analyze src/badge.tsx",
    "react check src/badge.tsx",
    "react usages src/badge.tsx",
    "queues edges",
    "queues related src/lonely.ts",
    "queues check",
    "server routes",
    "server edges",
    "server related src/lonely.ts",
    "server contracts",
    "infra resource-refs null_resource.quiet",
    "infra outputs infra",
    "infra test-for infra/main.tf",
    "dynamodb analyze",
    "dynamodb budgets --metrics metrics.json",
    "swift importers Sources/Quiet/Quiet.swift",
    "swift test-targets Sources/Quiet/Quiet.swift",
    "check",
    "tests plan --changed-file src/lonely.ts",
    "tests targets vitest src/lonely.ts",
    "tests impact src/lonely.ts",
    "tests why src/lonely.ts --changed src/badge.tsx",
    "tests graph empty-plan.json",
    "tests audit --plan audit-plan.json --observations audit-observations.json",
    "lock status",
    "skill",
    "changes diff --base-root . --head-root .",
    "lockfile diff --base HEAD",
    "ci impact src/lonely.ts",
    "ci env QUIET",
    "ci topology",
    "impacted-checks src/lonely.ts",
    "data-pw quiet --attribute data-pw",
    "effects cache --entry src/lonely.ts --config effects.yml",
    "rsc-callers src/badge.tsx",
    "registry-extension src/lonely.ts",
];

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
    for command in COMMANDS {
        let mut args: Vec<&str> = command.split_whitespace().collect();
        if !args.contains(&"--json") {
            args.extend(["--format", "json"]);
        }
        assert_json(project.path(), &args);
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
