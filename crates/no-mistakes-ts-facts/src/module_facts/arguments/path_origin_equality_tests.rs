use super::*;
use crate::module_facts::arguments::EnvDiagnostic;
use std::collections::hash_map::DefaultHasher;

fn hash(origin: &PathOrigin) -> u64 {
    let mut hasher = DefaultHasher::new();
    origin.hash(&mut hasher);
    hasher.finish()
}

#[test]
fn diagnostic_metadata_does_not_change_proof_identity() {
    let unknown = PathOrigin::unknown();
    let mut diagnostic = unknown.clone();
    diagnostic.env_diagnostic = Some(Box::new(EnvDiagnostic {
        name: "SCAN_ROOT".to_owned(),
        fallback: Some("src".to_owned()),
        captured: true,
        line: 3,
    }));
    diagnostic.captured_getter = Some(42);
    assert_eq!(unknown, diagnostic);
    assert_eq!(hash(&unknown), hash(&diagnostic));
    assert_eq!(
        PathOrigin::alternatives(vec![unknown.clone(), diagnostic]),
        unknown
    );
}

#[test]
fn proof_fields_remain_distinct() {
    let unknown = PathOrigin::unknown();
    let mut environment = unknown.clone();
    environment.env = Some("SCAN_ROOT".to_owned());
    assert_ne!(unknown, environment);
    let mut captured = environment.clone();
    captured.env = None;
    captured.captured_env = Some(Box::new(super::super::CapturedEnv {
        name: "SCAN_ROOT".to_owned(),
        offset: 42,
        entry: None,
    }));
    assert_ne!(environment, captured);
    let mut later_capture = captured.clone();
    later_capture.captured_env.as_mut().unwrap().offset = 43;
    assert_ne!(captured, later_capture);
    assert_ne!(hash(&captured), hash(&later_capture));
    assert_eq!(
        PathOrigin::alternatives(vec![environment, captured, later_capture])
            .atoms()
            .len(),
        3
    );
    let mut parameter = unknown.clone();
    parameter.param = Some(0);
    assert_ne!(unknown, parameter);
    let mut scalar = unknown.clone();
    scalar.require_scalar = true;
    assert_ne!(unknown, scalar);
    let mut opaque = unknown.clone();
    opaque.opaque_url_components = true;
    assert_ne!(unknown, opaque);
    let mut query = unknown.clone();
    query.url_query_or_fragment = true;
    assert_ne!(unknown, query);
    let mut basename = unknown.clone();
    basename.glob_match_base = true;
    assert_ne!(unknown, basename);
    let mut separator = unknown.clone();
    separator.has_path_separator = true;
    assert_ne!(unknown, separator);
    let mut trailing = unknown.clone();
    trailing.trailing_path_separator = true;
    assert_ne!(unknown, trailing);
}

#[test]
fn duplicate_proofs_discard_conflicting_capture_metadata() {
    let mut first = PathOrigin::unknown();
    first.env_diagnostic = Some(Box::new(EnvDiagnostic {
        name: "FIRST".to_owned(),
        fallback: None,
        captured: true,
        line: 1,
    }));
    first.captured_getter = Some(1);
    let mut second = first.clone();
    second.env_diagnostic.as_mut().unwrap().name = "SECOND".to_owned();
    second.captured_getter = Some(2);
    let merged = PathOrigin::alternatives(vec![first.clone(), second, first]);
    assert_eq!(merged, PathOrigin::unknown());
    assert!(merged.env_diagnostic.is_none());
    assert!(merged.captured_getter.is_none());
    assert!(merged.alternatives.is_empty());
}

#[test]
fn suffix_choice_merges_same_binding_ordinals_and_clears_incompatible() {
    let mut left_a = SuffixChoice::single(0, 10);
    let left_b = SuffixChoice::single(1, 10);
    assert!(left_a.same_binding(&left_b));
    assert!(!left_a.overlaps(&left_b));
    left_a.merge(&left_b);
    assert_eq!(left_a.binding, vec![10]);
    assert_eq!(left_a.ordinals, 0b11);
    assert!(left_a.overlaps(&SuffixChoice::single(0, 10)));
    assert!(left_a.overlaps(&left_b));

    let mut reversed = left_b.clone();
    reversed.merge(&SuffixChoice::single(0, 10));
    assert_eq!(reversed, left_a);

    let mut incompatible = left_a.clone();
    incompatible.merge(&SuffixChoice::single(0, 20));
    assert!(incompatible.is_empty());
    assert!(!incompatible.same_binding(&left_a));
    assert!(!incompatible.overlaps(&left_a));

    let mut empty_then_set = SuffixChoice::default();
    empty_then_set.merge(&left_b);
    assert!(empty_then_set.is_empty());

    let mut set_then_empty = left_a.clone();
    set_then_empty.merge(&SuffixChoice::default());
    assert!(set_then_empty.is_empty());
    assert!(SuffixChoice::single(32, 10).is_empty());
}

#[test]
fn alternatives_merge_suffix_choice_sets_without_extra_slots() {
    let mut first = PathOrigin::literal("left/data");
    first.suffix_choice = SuffixChoice::single(0, 10);
    let mut second = PathOrigin::literal("left/data");
    second.suffix_choice = SuffixChoice::single(1, 10);
    let mut third = PathOrigin::literal("right/data");
    third.suffix_choice = SuffixChoice::single(2, 10);

    let merged = PathOrigin::alternatives(vec![first.clone(), second, third]);
    assert_eq!(merged.atoms().len(), 2);
    assert_eq!(merged.atoms()[0].suffix_choice.binding, vec![10]);
    assert_eq!(merged.atoms()[0].suffix_choice.ordinals, 0b11);
    assert_eq!(merged.atoms()[1].suffix_choice.ordinals, 0b100);

    let mut other_binding = PathOrigin::literal("left/data");
    other_binding.suffix_choice = SuffixChoice::single(0, 20);
    let cleared = PathOrigin::alternatives(vec![first, other_binding]);
    assert!(cleared.alternatives.is_empty());
    assert!(cleared.suffix_choice.is_empty());
}
