use super::{snapshot_entry, FxHashMap, Recovered};

#[test]
fn snapshots_skip_unknown_bindings_but_keep_empty_and_populated_alternatives() {
    let bindings = [
        ("unknown", None),
        ("restricted", Some(Vec::new())),
        ("known", Some(vec![Recovered::empty(7)])),
    ];
    let saved: FxHashMap<_, _> = bindings
        .iter()
        .filter_map(|(name, values)| snapshot_entry(name, values))
        .collect();
    assert_eq!(saved.len(), 2);
    assert!(!saved.contains_key("unknown"));
    assert!(saved["restricted"].as_ref().unwrap().is_empty());
    assert_eq!(saved["known"].as_ref().unwrap()[0].line, 7);
}
