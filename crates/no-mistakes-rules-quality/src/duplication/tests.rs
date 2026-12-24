use super::*;
use no_mistakes_rule_kernel::baseline::BaselineFile;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Occurrences {
    baseline: BaselineFile,
    first_file_starts: Vec<u32>,
    second_file_start: u32,
    suppressed_first_file_starts: Vec<u32>,
}

fn span(file: &str, start: u32) -> CloneSpan {
    CloneSpan {
        file: file.to_owned(),
        start_line: start,
        end_line: start + 4,
        matched_lines: 5,
        start_offset: start * 10,
        end_offset: (start + 4) * 10,
        fingerprint: "same".to_owned(),
    }
}

#[test]
fn a_baseline_entry_only_exempts_its_original_occurrence() {
    let fixture: Occurrences = serde_json::from_str(include_str!(
        "../../../../fixtures/metrics/duplication/baseline-occurrences.json"
    ))
    .unwrap();
    let baseline = BaselineIndex::build(RULE_ID, Some(&fixture.baseline), &[]).unwrap();
    let matches = fixture
        .first_file_starts
        .iter()
        .map(|&start| CloneMatch {
            first: span("a.ts", start),
            second: span("b.ts", fixture.second_file_start),
            token_count: 25,
            similarity: 1.0,
        })
        .collect::<Vec<_>>();
    assert!(findings_for_matches(&matches[..1], &[], &baseline, None, None).is_empty());
    let reversed = matches.iter().rev().cloned().collect::<Vec<_>>();
    let findings = findings_for_matches(&reversed, &[], &baseline, None, None);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].0.line, 20);
    assert_eq!(findings[0].0.target.as_deref(), Some("b.ts#same:same#2"));
    let active = matches
        .iter()
        .filter(|matched| {
            !fixture
                .suppressed_first_file_starts
                .contains(&matched.first.start_line)
        })
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(
        findings_for_matches(&active, &matches, &baseline, None, None),
        findings
    );
    insta::assert_snapshot!(
        "repeated_baseline_target",
        serde_json::to_string_pretty(&findings[0].0).unwrap()
    );
}

#[test]
fn a_target_names_its_other_file_with_or_without_an_occurrence() {
    for (target, file) in [
        ("src/a.ts#0f:1e", Some("src/a.ts")),
        ("src/a.ts#0f:1e#2", Some("src/a.ts")),
        ("src/#a.ts#0f:1e#2", Some("src/#a.ts")),
        ("src/a.ts", None),
        ("src/a.ts#2", None),
        ("src/a.ts#0f", None),
        ("src/a.ts#0f:", None),
        ("src/a.ts#0f:xy", None),
    ] {
        assert_eq!(partner_file(target), file, "{target}");
    }
}
