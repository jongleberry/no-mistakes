use crate::codebase::rules::rule_ids::configurable_rule_ids;

use super::{
    applies, newly_named, FIRST_CONTENT_LINE, NEWLY_NAMED, NEWLY_NAMED_ON_ANY_LINE, OTHERS,
};
use serde_json::Value;
use std::path::Path;

#[test]
fn listed_rules_exist_and_report_whole_files_only_on_line_one() {
    for rule in [NEWLY_NAMED, NEWLY_NAMED_ON_ANY_LINE, OTHERS].concat() {
        assert!(configurable_rule_ids().any(|known| known == rule), "{rule}");
        assert!(applies(rule, Some(1), Some("subject")), "{rule}");
        assert!(!applies(rule, Some(2), Some("subject")), "{rule}");
        assert!(!applies(rule, None, Some("subject")), "{rule}");
    }
    assert!(!applies("rust-no-inline-tests", Some(1), None));
}

#[test]
fn a_missing_child_link_is_about_the_file_on_any_line() {
    assert!(configurable_rule_ids().any(|known| known == FIRST_CONTENT_LINE));
    assert!(applies(FIRST_CONTENT_LINE, Some(1), Some("child.md")));
    assert!(applies(FIRST_CONTENT_LINE, Some(5), Some("child.md")));
    assert!(!applies(FIRST_CONTENT_LINE, None, Some("child.md")));
}

#[test]
fn a_banned_pattern_match_keeps_its_line() {
    assert!(applies(
        "doc-consistency",
        Some(1),
        Some("banned-substring:old-host")
    ));
    assert!(!applies("doc-consistency", Some(1), None));
}

#[test]
fn parse_failures_were_always_named() {
    let rule = "package-json-registry-only";
    assert!(newly_named(rule, Some(1), Some("left")));
    assert!(!newly_named(rule, Some(1), Some("unanalyzable")));
    assert!(!newly_named("banned-paths", Some(1), Some("dist")));
}

#[test]
fn only_rules_with_shared_lines_are_newly_named_below_line_one() {
    let edge = Some("required direct edge missing: a -> b");
    assert!(newly_named("workflow-topology-policy", Some(12), edge));
    assert!(!newly_named(
        "package-json-registry-only",
        Some(12),
        Some("left")
    ));
}

#[test]
fn package_names_always_were_targets_of_the_closure_rule() {
    let rule = "forbidden-workspace-closure";
    assert!(newly_named(
        rule,
        Some(1),
        Some("unapproved normal dependency: mail")
    ));
    assert!(!newly_named(rule, Some(1), Some("@shared/mail")));
}

/// Findings that need no target, by rule and a part of the message: a file has one at a time.
/// `test-correspondence` keeps `baselineFile` rows of its own, which a new target would break.
const ONE_SUBJECT: &[(&str, &str)] = &[
    ("config-path-references", ": failed to parse YAML"),
    ("csharp-max-lines-per-file", " physical lines (max "),
    // These are about the lockfile, whichever package it lacks first.
    ("forbidden-workspace-closure", ": lockfile "),
    (
        "forbidden-workspace-closure",
        ": incomplete Cargo closure: ",
    ),
    ("lockfile-allowlist", ": lockfile is not allowed"),
    ("markdown-reachability", "reachable "),
    ("markdown-structure-budget", "oversized Markdown "),
    ("nextjs-no-api-routes", " routes are disabled"),
    ("require-test-per-subdir", ": no test file matching "),
    ("rust-max-lines-per-file", " code lines (max "),
    ("shellcheck-runner", ": shellcheck found "),
    ("strict-package-layout", ""),
    ("structured-config-policy", ": failed to parse "),
    ("swift-max-lines-per-file", " code lines (max "),
    ("test-correspondence", ""),
    (
        "vitest-project-mapping",
        " does not map to any Vitest project",
    ),
    ("vitest-test-correspondence", "no corresponding "),
];

/// Reports in snapshots that do not have the name of a rule.
const MORE_REPORTS: &[&str] = &[
    "forbidden_workspace_closure_cargo",
    "forbidden_workspace_closure_lockfile",
    "workflow_policy_bans_secrets",
    "workflow_policy_call_bindings",
];

/// Without a target, one baseline row covers every finding that the rule has in the file.
/// A rule added to these lists needs a snapshot with its name.
#[test]
fn saved_reports_name_the_subject_of_every_whole_file_finding() {
    let mut unnamed = std::collections::BTreeSet::new();
    let mut named = 0;
    let rules = [NEWLY_NAMED, NEWLY_NAMED_ON_ANY_LINE, OTHERS, MORE_REPORTS].concat();
    for name in rules {
        visit(&saved_report(name), &mut |rule, line, target, message| {
            let shared_line = NEWLY_NAMED_ON_ANY_LINE.contains(&rule) && line > Some(1);
            if !shared_line && !applies(rule, line, target) {
                return;
            }
            let one_subject = ONE_SUBJECT
                .iter()
                .any(|(known, part)| *known == rule && message.contains(part));
            if target.is_some() {
                named += 1;
            } else if !one_subject {
                unnamed.insert(format!("{rule}: {message}"));
            }
        });
    }
    assert!(unnamed.is_empty(), "{unnamed:#?}");
    assert!(named > 100, "{named}");
}

fn saved_report(name: &str) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let file = format!("{}.snap", name.replace('-', "_"));
    let shared = root
        .join("../no-mistakes-cli/tests/common/snapshots")
        .join(&file);
    let quality = root
        .join("../no-mistakes-rules-quality/tests/snapshots")
        .join(&file);
    let text = std::fs::read_to_string(shared)
        .or_else(|_| std::fs::read_to_string(quality))
        .unwrap_or_else(|error| panic!("{file}: {error}"));
    // An insta snapshot is a header between two `---` lines and then the report.
    let report = text.splitn(3, "---").nth(2).unwrap();
    serde_json::from_str(report).unwrap_or_else(|error| panic!("{file}: {error}"))
}

fn visit(value: &Value, found: &mut impl FnMut(&str, Option<usize>, Option<&str>, &str)) {
    match value {
        Value::Array(items) => items.iter().for_each(|item| visit(item, found)),
        Value::Object(fields) => {
            if let (Some(rule), Some(message)) = (value["rule"].as_str(), value["message"].as_str())
            {
                let line = value["line"].as_u64().map(|line| line as usize);
                found(rule, line, value["target"].as_str(), message);
            }
            fields.values().for_each(|field| visit(field, found));
        }
        _ => {}
    }
}
