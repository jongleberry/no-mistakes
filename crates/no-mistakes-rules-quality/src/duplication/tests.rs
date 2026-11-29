use super::*;
use no_mistakes_rule_kernel::baseline::BaselineFile;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Occurrences {
    baseline: BaselineFile,
    first_file_starts: Vec<u32>,
    second_file_start: u32,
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
    assert!(findings_for_matches(matches[..1].to_vec(), &baseline, None).is_empty());
    let findings = findings_for_matches(matches.into_iter().rev().collect(), &baseline, None);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].0.line, 20);
    assert_eq!(findings[0].0.target.as_deref(), Some("b.ts#same:same#2"));
    insta::assert_snapshot!(
        "repeated_baseline_target",
        serde_json::to_string_pretty(&findings[0].0).unwrap()
    );
}
