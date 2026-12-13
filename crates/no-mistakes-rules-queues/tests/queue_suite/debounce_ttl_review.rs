use super::common::extract_file_with_factories;
use std::path::PathBuf;

fn line_text(source: &str, line: usize) -> String {
    source
        .lines()
        .nth(line.saturating_sub(1))
        .unwrap_or("")
        .trim()
        .to_string()
}

#[test]
fn review_cases_find_known_ttl_and_abstain_when_unknown() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop/debounce-ttl-review/fixture/cases.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let facts = extract_file_with_factories(&path, &[]).unwrap();
    let findings: Vec<_> = facts
        .checks
        .iter()
        .filter(|check| check.kind == "debounce-ttl")
        .map(|check| line_text(&source, check.line))
        .collect();
    let abstained: Vec<_> = facts
        .debounce_ttl_abstentions
        .iter()
        .map(|&line| line_text(&source, line))
        .collect();
    for marker in [
        "bulk-const",
        "visible-child",
        "bulk-as",
        "bulk-rest",
        "flow-as",
        "flow-child",
        "bulk-elision",
    ] {
        assert!(
            findings.iter().any(|line| line.contains(marker)),
            "{marker} should be a finding, findings={findings:?} abstained={abstained:?}"
        );
    }
    assert!(
        findings.iter().all(|line| !line.contains("bulk-push")
            && !line.contains("bulk-bracket")
            && !line.contains("bulk-optional")),
        "mutated bulk initializers should not emit findings, findings={findings:?}"
    );
    for marker in ["bulk-clean", "\"plain\"", "mysteryChild"] {
        assert!(
            findings.iter().all(|line| !line.contains(marker))
                && abstained.iter().all(|line| !line.contains(marker)),
            "{marker} should stay clean, findings={findings:?} abstained={abstained:?}"
        );
    }
    for marker in [
        "dynamicJobs",
        "getQueueOptions",
        "bulk-spread-rest",
        "mutableJobs",
        "spread-queue",
        "addBulk(bulkLetJobs)",
        "bulk-deep",
        "flow-ghost",
        "flow-opaque",
        "flow-computed",
        "addBulk(bulkBracketJobs)",
        "addBulk(bulkOptionalJobs)",
        "addBulk(bulkDeclared)",
        "addBulk(lateJobs)",
        "flow-undeclared",
    ] {
        assert!(
            abstained.iter().any(|line| line.contains(marker)),
            "{marker} should abstain, findings={findings:?} abstained={abstained:?}"
        );
        assert!(
            findings.iter().all(|line| !line.contains(marker)),
            "{marker} should not be a finding, findings={findings:?}"
        );
    }
}

#[test]
fn followup_cases_cover_scoped_modes_mutations_absent_options_bulk_budget_and_shared_children() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop/debounce-ttl-followups/fixture/cases.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let facts = extract_file_with_factories(&path, &[]).unwrap();
    let findings: Vec<_> = facts
        .checks
        .iter()
        .filter(|check| check.kind == "debounce-ttl")
        .map(|check| line_text(&source, check.line))
        .collect();
    let abstained: Vec<_> = facts
        .debounce_ttl_abstentions
        .iter()
        .map(|&line| line_text(&source, line))
        .collect();

    for marker in [
        "outer-mode-finding",
        "alias-mode-finding",
        "template-mode-finding",
    ] {
        assert!(
            findings.iter().any(|line| line.contains(marker)),
            "{marker} should be a finding, findings={findings:?}"
        );
    }
    let shared_child_findings = facts
        .checks
        .iter()
        .filter(|check| {
            check.kind == "debounce-ttl" && check.job.as_deref() == Some("shared-child")
        })
        .count();
    assert_eq!(
        shared_child_findings, 1,
        "shared child should be analyzed once, checks={:?}",
        facts.checks
    );
    assert!(
        facts.checks.iter().all(|check| {
            !matches!(
                check.job.as_deref(),
                Some("mutated-child" | "mutated-bulk-mode")
            )
        }),
        "mutated child or bulk job should not emit a finding, checks={:?}",
        facts.checks
    );
    for marker in [
        "shadowed-mode-clean",
        "inline-undef-opts",
        "inline-null-opts",
        "const-undef-opts",
        "const-null-opts",
        "const-null-dedup",
        "const-str-dedup",
        "q-undef",
        "q-null",
    ] {
        assert!(
            findings.iter().all(|line| !line.contains(marker))
                && abstained.iter().all(|line| !line.contains(marker)),
            "{marker} should stay clean, findings={findings:?} abstained={abstained:?}"
        );
    }
    for marker in [
        "mutable-mode-abstain",
        "mutated-opts",
        "mutated-dedup",
        "mutated-spread",
        "mutated-alias-dedup",
        "mutated-destructured-opts",
        "mutated-update-dedup",
        "mutated-cast-dedup",
        "addBulk(b7)",
        "addBulk(mutatedBulkJobs)",
        "children: [mutatedChild]",
    ] {
        assert!(
            abstained.iter().any(|line| line.contains(marker)),
            "{marker} should abstain, abstained={abstained:?}"
        );
        assert!(
            findings.iter().all(|line| !line.contains(marker)),
            "{marker} should not be a finding, findings={findings:?}"
        );
    }
}
