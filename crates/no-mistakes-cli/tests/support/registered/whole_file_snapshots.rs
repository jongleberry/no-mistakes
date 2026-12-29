use no_mistakes_core::check_ratchet::advisories::whole_file::{
    applies, NEWLY_NAMED, NEWLY_NAMED_ON_ANY_LINE, OTHERS,
};
use serde_json::Value;
use std::path::Path;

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
    let shared = root.join("tests/common/snapshots").join(&file);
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
