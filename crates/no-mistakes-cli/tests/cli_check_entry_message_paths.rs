use std::path::{Path, PathBuf};
use std::process::Command;

fn run_check(root: &Path, config: &Path, extra_args: &[&str]) -> serde_json::Value {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "--lock-timeout",
            "0",
            "--jobs",
            "1",
            "check",
            "--format",
            "json",
            "--root",
        ])
        .arg(root)
        .arg("--config")
        .arg(config)
        .args(extra_args)
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    serde_json::from_str(&stdout).unwrap_or_else(|err| {
        panic!("{root:?} {config:?}: {err}\nstdout: {stdout}\nstderr: {stderr}")
    })
}

fn assert_all_prefixed(
    report: &serde_json::Value,
    rule: &str,
    prefix: &str,
    channel: &str,
) -> usize {
    let Some(items) = report[channel].as_array() else {
        return 0;
    };
    let matching: Vec<_> = items
        .iter()
        .filter(|item| item["rule"].as_str() == Some(rule))
        .collect();
    for item in &matching {
        let field = if channel == "suppressed" {
            "reason"
        } else {
            "message"
        };
        let text = item[field].as_str().expect("message/reason string");
        assert!(
            text.starts_with(prefix),
            "{rule} ({channel}): expected prefix {prefix:?} in {text:?}"
        );
    }
    matching.len()
}

fn cases_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases")
}

#[test]
fn self_prefixed_entry_message_covers_fixed_emission_paths() {
    let tc = cases_dir();
    let cases = [
        (
            "workflow-topology-policy",
            "rules/workflow-topology-policy/fixture/reusable-concurrency",
            "rules/workflow-topology-policy/configs/reusable-concurrency-entry-message.yml",
            "Fix workflow topology. ",
            "advisories",
            Some(".github/workflows/malformed.yml"),
            &[][..],
        ),
        (
            "entrypoint-effect-barrier",
            "rules/entrypoint-effect-barrier/config",
            "rules/entrypoint-effect-barrier/config/entry-message.yml",
            "Fix barrier config. ",
            "rules",
            Some("entry-message.yml"),
            &[][..],
        ),
        (
            "query-reached-per-item",
            "rules/query-reached-per-item/language-call-policy",
            "rules/query-reached-per-item/language-call-policy/entry-message.yml",
            "Batch per-item effects. ",
            "advisories",
            Some("rust roots"),
            &[][..],
        ),
        (
            "query-reached-per-item",
            "rules/query-reached-per-item/table-calls/policy",
            "rules/query-reached-per-item/table-calls/policy/entry-message.yml",
            "Batch per-item effects. ",
            "rules",
            None,
            &[][..],
        ),
        (
            "postgres-no-transformed-uuid-predicates",
            "rules/postgres-no-transformed-uuid-predicates/empty-replay/fixture",
            "rules/postgres-no-transformed-uuid-predicates/empty-replay/fixture/entry-message.yml",
            "Check UUID migrations. ",
            "rules",
            None,
            &[][..],
        ),
        (
            "postgres-no-transformed-uuid-predicates",
            "rules/postgres-no-transformed-uuid-predicates/undeclared-executors-with-catalog",
            "rules/postgres-no-transformed-uuid-predicates/undeclared-executors-with-catalog/entry-message.yml",
            "Declare DB executors. ",
            "rules",
            Some("query.mts"),
            &[][..],
        ),
        (
            "postgres-no-duplicate-keyed-lookups",
            "rules/postgres-require-query-annotation/fixture/undeclared-executors",
            "rules/postgres-no-duplicate-keyed-lookups/configs/undeclared-executors-entry-message.yml",
            "Declare DB executors. ",
            "rules",
            Some("query.mts"),
            &[][..],
        ),
        (
            "postgres-lock-reason",
            "rules/postgres-lock-reason/fixture/ratchet",
            "rules/postgres-lock-reason/fixture/ratchet/entry-message.yml",
            "Document lock reason. ",
            "suppressed",
            None,
            &["--include-suppressed"][..],
        ),
        (
            "nextjs-no-interrupt-below-loading",
            "nextjs-no-interrupt-below-loading-factory",
            "nextjs-no-interrupt-below-loading-factory/check-entry-message.yml",
            "Move interrupt above loading. ",
            "suppressed",
            Some("web/app/suppressed/page.tsx"),
            &["--include-suppressed"][..],
        ),
        (
            "queue-no-enqueue-in-transaction",
            "rules/queue-no-enqueue-in-transaction/go-input",
            "rules/queue-no-enqueue-in-transaction/go-input/entry-message.yml",
            "Release it first. ",
            "advisories",
            Some("broken.go"),
            &[][..],
        ),
        (
            "queue-no-enqueue-in-transaction",
            "rules/queue-no-enqueue-in-transaction/python-input",
            "rules/queue-no-enqueue-in-transaction/python-input/entry-message.yml",
            "Release it first. ",
            "advisories",
            Some("broken.py"),
            &[][..],
        ),
        (
            "queue-no-enqueue-in-transaction",
            "rules/queue-no-enqueue-in-transaction/native",
            "rules/queue-no-enqueue-in-transaction/native/entry-message.yml",
            "Release it first. ",
            "advisories",
            None,
            &[][..],
        ),
        (
            "github-actions-workflow-script-paths",
            "rules/github-actions-workflow-script-paths/edge-cases",
            "rules/github-actions-workflow-script-paths/configs/entry-message-edge-cases.yml",
            "Keep script paths synced. ",
            "rules",
            Some(".github/workflows/invalid.yml"),
            &[][..],
        ),
    ];

    for (rule, root_rel, config_rel, prefix, channel, expected_file, extra) in cases {
        let report = run_check(&tc.join(root_rel), &tc.join(config_rel), extra);
        let count = assert_all_prefixed(&report, rule, prefix, channel);
        assert!(count > 0, "{rule} {root_rel}: no {channel} items: {report}");
        for other in ["rules", "advisories", "suppressed"] {
            if other != channel {
                assert_all_prefixed(&report, rule, prefix, other);
            }
        }
        if let Some(file) = expected_file {
            assert!(
                report[channel]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|item| item["rule"] == rule && item["file"] == file),
                "{rule} {root_rel}: missing {file} in {channel}: {}",
                report[channel]
            );
        }
    }
}

#[test]
fn query_reached_per_item_callback_unresolved_prefixes_entry_message() {
    let tc = cases_dir();
    let report = run_check(
        &tc.join("rules/query-reached-per-item/callback-resolution-boundaries"),
        &tc.join("rules/query-reached-per-item/callback-resolution-boundaries/entry-message.yml"),
        &[],
    );
    let mut total = 0;
    for channel in ["rules", "advisories"] {
        total += assert_all_prefixed(
            &report,
            "query-reached-per-item",
            "Batch per-item effects. ",
            channel,
        );
    }
    assert!(total > 0, "expected callback findings/advisories: {report}");
    let hit_unresolved = ["rules", "advisories"].into_iter().any(|channel| {
        report[channel].as_array().is_some_and(|items| {
            items.iter().any(|item| {
                item["rule"] == "query-reached-per-item"
                    && item["message"].as_str().is_some_and(|m| {
                        m.contains("unresolved target") || m.contains("default initializer")
                    })
            })
        })
    });
    assert!(
        hit_unresolved,
        "expected unresolved callback finding: {report}"
    );
}

fn committed_base(base: &Path) -> tempfile::TempDir {
    let repository = super::saved_fixture::materialize_path(base);
    let root = repository.path();
    let git = git2::Repository::init(root).unwrap();
    let mut index = git.index().unwrap();
    index
        .add_all(["*"], git2::IndexAddOption::DEFAULT, None)
        .unwrap();
    index.write().unwrap();
    let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
    let author = git2::Signature::now("Fixture", "fixture@example.invalid").unwrap();
    git.commit(Some("HEAD"), &author, &author, "base", &tree, &[])
        .unwrap();
    repository
}

#[test]
fn coverage_patch_diff_and_excused_entries_prefix_entry_message() {
    let base = cases_dir().join("rules/coverage-patch/fixture/aggregate/base");
    let patch = cases_dir().join("rules/coverage-patch/fixture/aggregate/patch");
    let copy = committed_base(&base);
    let root = copy.path();
    for file in ["excused.mts", "large.ts", "small.ts"] {
        std::fs::copy(patch.join(file), root.join(file)).unwrap();
    }

    let diff_report = run_check(root, &root.join("entry-message-diff.yml"), &[]);
    let diff_count = assert_all_prefixed(
        &diff_report,
        "coverage-patch",
        "Cover changed lines. ",
        "rules",
    );
    assert!(diff_count >= 2, "expected 2+ diff findings: {diff_report}");

    let excused_report = run_check(
        root,
        &root.join("entry-message-excused.yml"),
        &["--include-suppressed"],
    );
    let excused_count = assert_all_prefixed(
        &excused_report,
        "coverage-patch",
        "Cover changed lines. ",
        "suppressed",
    );
    assert!(
        excused_count > 0,
        "expected suppressed excused line: {excused_report}"
    );
    assert_all_prefixed(
        &excused_report,
        "coverage-patch",
        "Cover changed lines. ",
        "rules",
    );
}
