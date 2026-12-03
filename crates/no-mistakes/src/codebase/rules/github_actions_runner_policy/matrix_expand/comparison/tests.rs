use super::*;

#[test]
fn comparison_work_accounts_for_repeated_data_without_reclassifying_it() {
    let exemplar = Value::String("tiny".into());
    let key: Arc<str> = "axis".into();
    let row = Row::from([(Arc::clone(&key), &exemplar)]);
    let pairs = [(Arc::clone(&key), &exemplar)];
    let mut budget = ComparisonBudget { remaining: 32, ..ComparisonBudget::default() };
    assert!(matches!(budget.entry(&row, &pairs, false), Ok(Match::Yes)));
    assert_eq!(budget.visited.len(), 1);
    assert_eq!(budget.remaining, 12);
    assert!(budget.entry(&row, &pairs, false).is_err());

    let payload = Value::String("x".repeat(128));
    let row = Row::from([(Arc::clone(&key), &payload)]);
    let pairs = [(key, &payload)];
    let mut budget = ComparisonBudget { remaining: 32, ..ComparisonBudget::default() };
    assert!(budget.entry(&row, &pairs, false).is_err());
    assert!(budget.visited.is_empty());
}

#[test]
fn comparison_classification_keeps_definite_mismatches_and_checks_overlays() {
    let gate: Arc<str> = Arc::from("gate");
    let runner: Arc<str> = Arc::from("runner");
    let dynamic = Value::String("${{ inputs.gate }}".into());
    let small = Value::String("fleet-small".into());
    let same = Value::String("fleet-small".into());
    let large = Value::String("fleet-large".into());
    let row = Row::from([(Arc::clone(&gate), &dynamic), (Arc::clone(&runner), &small)]);
    let mut budget = ComparisonBudget::default();
    let only_gate = [(Arc::clone(&gate), &small)];
    assert!(matches!(budget.entry(&row, &only_gate, false), Ok(Match::Uncertain("a dynamic matrix value"))));
    let mismatching_runner = [(gate, &small), (Arc::clone(&runner), &large)];
    assert!(matches!(budget.entry(&row, &mismatching_runner, false), Ok(Match::No)));
    assert!(budget.same_value(row.get(&runner), &small).unwrap());
    assert!(budget.same_value(row.get(&runner), &same).unwrap());
    assert!(!budget.same_value(row.get(&runner), &large).unwrap());
    assert!(!budget.same_value(None, &large).unwrap());

    let overlay = [(Arc::from("metadata"), &large)];
    assert!(matches!(budget.entry(&row, &overlay, true), Ok(Match::Yes)));
    assert!(matches!(budget.entry(&row, &overlay, false), Ok(Match::No)));
}
