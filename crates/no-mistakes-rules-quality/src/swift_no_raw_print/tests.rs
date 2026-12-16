use super::{evaluate, DEFAULT_MESSAGE};
use std::collections::BTreeMap;

#[test]
fn flags_raw_call_facts_once_per_line() {
    let calls: BTreeMap<&str, Vec<usize>> =
        serde_json::from_str(include_str!("fixtures/calls.json")).unwrap();
    let findings: Vec<_> = calls
        .into_iter()
        .flat_map(|(file, lines)| evaluate(file, lines.into_iter(), DEFAULT_MESSAGE))
        .collect();
    let locations: Vec<_> = findings.iter().map(|f| (f.file.as_str(), f.line)).collect();
    assert_eq!(
        locations,
        [
            ("FeedView.swift", 4),
            ("FeedView.swift", 7),
            ("Qualified.swift", 2)
        ]
    );
    assert!(findings.iter().all(|f| f.message == DEFAULT_MESSAGE));
}
