use super::*;

#[test]
fn joins_concrete_transaction_phases_and_retains_only_agreed_isolation() {
    use SqlIsolation::{Other, Serializable, Unknown};
    use SqlIsolationEffect::{Closed, Existing, Open};

    let initial = Transaction::open(Serializable);
    let unchanged = initial.apply(None).join(initial.apply(Some(Open(None))));
    assert!(unchanged.phase == Phase::Open);
    assert_eq!(unchanged.isolation, Serializable);

    let opened = initial.apply(Some(Open(Some(Other))));
    let existing = initial.apply(Some(Existing(Other)));
    let agreed = opened.join(existing);
    assert!(agreed.phase == Phase::Open);
    assert_eq!(agreed.isolation, Other);
    let mixed_levels = initial.join(agreed);
    assert!(mixed_levels.phase == Phase::Open);
    assert_eq!(mixed_levels.isolation, Unknown);

    let ended = initial.apply(Some(Closed));
    let ignored_set = ended.apply(Some(Existing(Other)));
    assert!(ignored_set.phase == Phase::Closed);
    assert_eq!(ignored_set.isolation, Unknown);
    let mixed_phases = ended.join(opened);
    assert!(mixed_phases.phase == Phase::Unknown);
    assert_eq!(mixed_phases.isolation, Unknown);
}
