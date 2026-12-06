use super::common::{analyze_project, fixture, suppress_queue_findings};
use no_mistakes_rules_queues::CheckSeverity;
use std::path::Path;

#[test]
fn job_state_as_record_findings_snapshot() {
    let root = fixture("job-state-as-record");
    let report = analyze_project(&root, None, &[]).unwrap();
    let findings: Vec<_> = report
        .check
        .iter()
        .filter(|finding| finding.kind == "job-state-as-record")
        .collect();
    assert!(!findings.is_empty());
    assert!(findings
        .iter()
        .all(|finding| finding.severity == Some(CheckSeverity::Advisory)));
    assert!(findings
        .iter()
        .all(|finding| finding.file != "admin/dashboard.ts"));
    let rows: Vec<_> = findings
        .iter()
        .map(|finding| {
            serde_json::json!({
                "kind": finding.kind,
                "severity": finding.severity,
                "file": finding.file,
                "line": finding.line,
                "queueFile": finding.queue_file,
                "queueName": finding.queue_name,
                "message": finding.message,
                "sourceLine": source_line(&root, &finding.file, finding.line),
            })
        })
        .collect();
    let finding_count = findings.len();
    let snapshot = serde_json::to_string_pretty(&rows).unwrap();
    insta::assert_snapshot!(snapshot);

    let unresolved_diags: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| d.message.contains("job-state-as-record was not judged"))
        .collect();
    assert_eq!(
        unresolved_diags.len(),
        2,
        "unresolved non-queue receivers in nonQueueReceiver must emit a diagnostic, while Set.add must not: {:#?}",
        unresolved_diags
    );
    assert!(
        unresolved_diags.iter().all(|d| d.file == "usage.ts"),
        "{:#?}",
        unresolved_diags
    );

    let mut suppressed = report.check;
    suppress_queue_findings(&root, &mut suppressed);
    let remaining: Vec<_> = suppressed
        .iter()
        .filter(|finding| finding.kind == "job-state-as-record")
        .collect();
    assert_eq!(remaining.len() + 1, finding_count);
}

fn source_line(root: &Path, file: &str, line: usize) -> String {
    let text = std::fs::read_to_string(root.join(file)).unwrap_or_default();
    text.lines()
        .nth(line.saturating_sub(1))
        .unwrap_or("")
        .trim()
        .to_string()
}
