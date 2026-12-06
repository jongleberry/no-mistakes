use super::common::{analyze_project, fixture, suppress_queue_findings};
use no_mistakes_rules_queues::graph_model::CheckFinding;
use std::path::Path;

#[test]
fn job_scheduler_templates_flag_literal_options_and_abstain_when_unknown() {
    let root = fixture("job-scheduler-template");
    let report = analyze_project(&root, None, &[]).unwrap();
    assert!(
        report.producers.is_empty(),
        "scheduler templates are not producers: {:?}",
        report.producers
    );
    assert!(
        report.workers.is_empty(),
        "scheduler templates are not workers: {:?}",
        report.workers
    );
    assert!(
        report
            .check
            .iter()
            .all(|finding| finding.kind == "scheduler-template-option"),
        "unexpected queue findings: {:?}",
        report.check
    );
    for file in ["clean.ts", "abstain.ts", "widgets.ts"] {
        assert!(
            !report
                .check
                .iter()
                .any(|finding| finding.file.ends_with(file)),
            "{file} should abstain, check: {:?}",
            report.check
        );
    }
    assert_eq!(
        report
            .check
            .iter()
            .filter(|finding| finding.file == "arrow-scope.ts")
            .map(|finding| finding.line)
            .collect::<Vec<_>>(),
        [4, 18]
    );
    let mut findings = report.check.clone();
    findings.sort();
    assert!(findings.len() > 4, "{findings:?}");
    for option in ["delay", "deduplication", "parent", "jobId"] {
        assert!(
            findings
                .iter()
                .any(|finding| { finding.message.contains(&format!("`{option}`")) }),
            "{option} should be named, check: {findings:?}"
        );
    }
    let factory_findings = findings
        .iter()
        .filter(|finding| finding.file == "factory-scope.ts")
        .collect::<Vec<_>>();
    assert_eq!(factory_findings.len(), 1, "{factory_findings:?}");
    assert_eq!(factory_findings[0].line, 3);
    let bound_before_import = findings
        .iter()
        .filter(|finding| finding.file == "factory-before-import.ts")
        .collect::<Vec<_>>();
    assert_eq!(bound_before_import.len(), 1, "{bound_before_import:?}");
    assert_eq!(bound_before_import[0].line, 1);
    let spread_findings = findings
        .iter()
        .filter(|finding| finding.file == "cyclic-spreads.ts")
        .collect::<Vec<_>>();
    assert_eq!(spread_findings.len(), 1, "{spread_findings:?}");
    assert_eq!(spread_findings[0].line, 10);
    let switch_findings = findings
        .iter()
        .filter(|finding| finding.file == "switch-scope.ts")
        .collect::<Vec<_>>();
    assert_eq!(switch_findings.len(), 1, "{switch_findings:?}");
    assert_eq!(switch_findings[0].line, 9);
    let replacements = findings
        .iter()
        .filter(|finding| finding.file == "opts-replacement.ts")
        .collect::<Vec<_>>();
    assert_eq!(replacements.len(), 2, "{replacements:?}");
    assert!(replacements[0].message.starts_with("`jobId`"));
    assert!(replacements[1].message.starts_with("`deduplication`"));
    insta::assert_snapshot!(render(&root, &findings));

    suppress_queue_findings(&root, &mut findings);
    let count = |file: &str| {
        findings
            .iter()
            .filter(|finding| finding.file.ends_with(file))
            .count()
    };
    assert_eq!(count("disabled.ts"), 1);
    assert!(findings.iter().any(|finding| {
        finding.file.ends_with("disabled.ts") && finding.message.contains("`jobId`")
    }));
    assert_eq!(count("file-disabled.ts"), 0);
}

fn render(root: &Path, findings: &[CheckFinding]) -> String {
    let mut lines = Vec::new();
    for finding in findings {
        let source = std::fs::read_to_string(root.join(&finding.file)).unwrap();
        let source_line = source
            .lines()
            .nth(finding.line.saturating_sub(1))
            .unwrap_or("")
            .trim();
        lines.push(format!(
            "{}:{}: {} | {}",
            finding.file, finding.line, finding.message, source_line
        ));
    }
    lines.join("\n")
}
