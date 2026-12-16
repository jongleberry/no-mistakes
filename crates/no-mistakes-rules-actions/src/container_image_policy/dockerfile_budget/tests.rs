use super::*;
use crate::container_image_policy::policy::diagnostic_bytes;
use no_mistakes_rule_kernel::disable_comments::DirectiveSource;
use no_mistakes_rule_kernel::suppression::retain_unsuppressed_with_index;

#[test]
fn suppressed_images_and_excess_advisories_leave_room_for_visible_failures() {
    let index = DirectiveSource(
        "# no-mistakes-disable-next-line container-image-policy: fixture\nFROM ignored",
    );
    let rel = "Dockerfile";
    let mut budget = DockerfileBudget::new_with_custom_message(rel, Some(&index), None);
    let mut output = AnalysisDiagnostics::default();
    let oversized = "x".repeat(MAX_DIAGNOSTIC_BYTES);
    let mut suppressed = AnalysisDiagnostics::default();
    suppressed
        .findings
        .push(finding(rel, 2, "ignored", oversized.clone()));
    assert!(budget.append(suppressed, &mut output));

    let mut advisory = AnalysisDiagnostics::default();
    advisory
        .advisories
        .push(finding(rel, 3, "unknown", oversized.clone()));
    advisory
        .advisories
        .push(finding(rel, 4, "unknown", oversized.clone()));
    assert!(budget.append(advisory, &mut output));
    assert_eq!(output.advisories.len(), 1);

    let mut visible = AnalysisDiagnostics::default();
    visible
        .findings
        .push(finding(rel, 5, "redis:7", "disallowed".to_owned()));
    assert!(budget.append(visible, &mut output));
    retain_unsuppressed_with_index(&mut output.findings, &index);
    assert_eq!(output.findings.len(), 1);
    assert_eq!(output.findings[0].target.as_deref(), Some("redis:7"));

    let mut failure = AnalysisDiagnostics::default();
    failure.findings.push(finding(rel, 6, "large", oversized));
    assert!(!budget.append(failure, &mut output));
    assert!(output.findings[1]
        .message
        .contains("exceeded their byte budget"));
}

#[test]
fn budget_preserves_distinct_suppressed_advisories_and_reports_visible_overflow_once() {
    let source = concat!(
        "# no-mistakes-disable-next-line container-image-policy: first fixture\n",
        "FROM ignored\n",
        "FROM ignored # no-mistakes-disable-line container-image-policy: second fixture\n",
    );
    let index = DirectiveSource(source);
    let rel = "Dockerfile";
    let mut budget = DockerfileBudget::new_with_custom_message(rel, Some(&index), None);
    let mut output = AnalysisDiagnostics::default();
    let oversized = "x".repeat(MAX_DIAGNOSTIC_BYTES);
    for (line, detail) in [
        (2, oversized.clone()),
        (2, "another finding on the first line".to_owned()),
        (3, "finding on the second line".to_owned()),
        (4, oversized),
        (5, "excess advisory".to_owned()),
    ] {
        let mut staged = AnalysisDiagnostics::default();
        staged
            .advisories
            .push(finding(rel, line, "unknown", detail));
        assert!(budget.append(staged, &mut output));
    }
    assert_eq!(
        output
            .advisories
            .iter()
            .map(|item| item.line)
            .collect::<Vec<_>>(),
        [2, 3, 4]
    );
    assert!(diagnostic_bytes(&output.advisories) < 1024);
    assert!(output.advisories[0]
        .message
        .contains("matched this directive"));
    assert!(output.advisories[2]
        .message
        .contains("exceeded their byte budget"));
}
