use super::{ArrayState, State, UnanalyzableReason};
use rustc_hash::FxHashSet;

#[test]
fn case_insensitive_invalidation_preserves_empty_arrays_and_unrelated_derivations() {
    let mut state = State::default();
    state.write("ITEMS", false);
    state.write("Items", true);
    state.write("unrelated", true);
    state.record_derivation("items", "source", false);
    state.record_derivation("alias", "ITEMS", true);
    state.record_derivation("kept", "unrelated", true);

    let mut direct = state.clone();
    direct.touch_ci_empty("items");
    assert!(direct.arrays["ITEMS"] == ArrayState::Empty);
    assert!(direct.arrays["Items"] == ArrayState::MaybeEmpty);

    state.invalidate_ci(&FxHashSet::from_iter(["items".to_owned()]));
    assert!(state.arrays["ITEMS"] == ArrayState::Empty);
    assert!(state.arrays["Items"] == ArrayState::MaybeEmpty);
    assert!(state.arrays["unrelated"] == ArrayState::Nonempty);
    assert_eq!(state.derived_from.len(), 1);
    assert_eq!(state.derived_from["kept"], ("unrelated".to_owned(), true));
}

#[test]
fn local_redeclaration_remains_in_the_write_summary() {
    let mut state = State::collect_writes();
    state.redeclare_local("items", false);
    state.redeclare_local("items", true);
    assert!(state.arrays["items"] == ArrayState::Empty);
    assert!(state.into_writes().locals.contains("items"));
}

#[test]
fn local_visibility_changes_weaken_loop_entry_facts() {
    let before = State::default();
    let mut with_local = before.clone();
    with_local.declare_local("items", false);
    assert!(before.weakened_by(&with_local));
    assert!(with_local.weakened_by(&before));
}

#[test]
fn changed_derivation_weakens_the_state_at_a_join() {
    let mut entry = State::default();
    entry.record_derivation("derived", "original", true);
    let mut incoming = entry.clone();
    assert!(!entry.weakened_by(&incoming));

    incoming.record_derivation("derived", "replacement", true);
    let mut joined = entry.clone();
    joined.merge(&incoming);
    assert!(entry.weakened_by(&joined));
    assert!(joined.derived_from.is_empty());
}

#[test]
fn invalidate_drops_derivations_sourced_from_a_touched_name() {
    let mut state = State::default();
    state.record_derivation("kept", "other", true);
    state.record_derivation("dropped", "touched", false);
    let mut touches = FxHashSet::default();
    touches.insert("touched".to_owned());

    state.invalidate(&FxHashSet::default(), &touches);

    assert_eq!(
        state
            .derived_from
            .get("kept")
            .map(|(src, exact)| (src.as_str(), *exact)),
        Some(("other", true))
    );
    assert!(!state.derived_from.contains_key("dropped"));
}

#[test]
fn merge_keeps_an_empty_array_the_other_side_could_not_analyze() {
    let mut left = State::default();
    left.set_known("items", ArrayState::Empty);
    let mut right = State::default();
    right
        .unanalyzable
        .insert("items".to_owned(), UnanalyzableReason::DynamicUnset);

    left.merge(&right);

    assert!(left.arrays.get("items") == Some(&ArrayState::MaybeEmpty));
    assert!(!left.unanalyzable.contains_key("items"));
}
