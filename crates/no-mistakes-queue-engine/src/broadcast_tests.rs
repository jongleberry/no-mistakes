use super::match_subject;

#[test]
fn star_matches_exactly_one_subject_segment() {
    assert!(match_subject("orders.*", "orders.placed"));
    assert!(!match_subject("orders.*", "orders"));
    assert!(!match_subject("orders.*", "orders.placed.customer"));
    assert!(match_subject("orders.*.issues", "orders.1.issues"));
    assert!(!match_subject("orders.*.issues", "orders.1.other"));
}

#[test]
fn greater_than_matches_one_or_more_trailing_segments() {
    assert!(match_subject("audit.>", "audit.created"));
    assert!(match_subject("audit.>", "audit.created.deep"));
    assert!(!match_subject("audit.>", "audit"));
    assert!(match_subject("projects.*.issues.>", "projects.1.issues.2"));
    assert!(!match_subject("projects.*.issues.>", "projects.1.other.2"));
}

#[test]
fn literal_segments_match_exactly() {
    assert!(match_subject("orders.placed", "orders.placed"));
    assert!(!match_subject("orders.placed", "orders.cancelled"));
    assert!(!match_subject("orders.placed", "orders.placed.customer"));
}

#[test]
fn misplaced_greater_than_does_not_match() {
    assert!(!match_subject("audit.>.created", "audit.one.created"));
}
