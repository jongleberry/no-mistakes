use super::common::{analyze_project, fixture, suppress_queue_findings};
use no_mistakes_rule_kernel::config::queues::JobRetentionKey;
use no_mistakes_rules_queues::extract_model::{RetentionEvidence, RetentionValue};
use std::path::Path;

#[test]
fn unbounded_job_retention_findings_and_dedup_snapshot() {
    let root = fixture("unbounded-retention");
    let report = analyze_project(&root, None, &[]).unwrap();
    let findings: Vec<_> = report
        .check
        .iter()
        .filter(|finding| {
            matches!(
                finding.kind.as_str(),
                "unbounded-job-retention" | "missing-job-option"
            )
        })
        .map(|finding| {
            serde_json::json!({
                "kind": finding.kind,
                "file": finding.file,
                "line": finding.line,
                "queueFile": finding.queue_file,
                "queueName": finding.queue_name,
                "job": finding.job,
                "message": finding.message,
                "sourceLine": source_line(&root, &finding.file, finding.line),
            })
        })
        .collect();
    assert!(
        findings
            .iter()
            .all(|row| row["file"] != "allowed/scripts.ts" && row["file"] != "allowed-dot.ts"),
        "allowPaths must skip allowed/scripts.ts and ./allowed-dot.ts: {findings:?}"
    );
    assert!(
        findings
            .iter()
            .all(|row| !(row["kind"] == "missing-job-option" && row["job"] == "missing-fail")),
        "missing-job-option must not duplicate retention-covered removeOnFail: {findings:?}"
    );
    let snapshot = serde_json::to_string_pretty(&findings).unwrap();
    insta::assert_snapshot!(snapshot);

    let mut suppressed = report.check;
    suppress_queue_findings(&root, &mut suppressed);
    assert!(suppressed
        .iter()
        .all(|finding| finding.job.as_deref() != Some("suppressed-job")));
}

#[test]
fn retention_evidence_absorb_tracks_unknown_keys() {
    let mut ev = RetentionEvidence::default();
    ev.absorb(&RetentionEvidence::default(), true);
    assert_eq!(
        ev.get(JobRetentionKey::RemoveOnComplete),
        Some(RetentionValue::Unknown)
    );
    assert_eq!(
        ev.get(JobRetentionKey::RemoveOnFail),
        Some(RetentionValue::Unknown)
    );
}

fn source_line(root: &Path, file: &str, line: usize) -> String {
    let text = std::fs::read_to_string(root.join(file)).unwrap_or_default();
    text.lines()
        .nth(line.saturating_sub(1))
        .unwrap_or("")
        .trim()
        .to_string()
}
