use super::simple_suffix;

#[test]
fn only_a_leading_exclamation_is_glob_negation() {
    assert!(simple_suffix(&["data".to_owned(), "!cache".to_owned()]));
    assert!(!simple_suffix(&["!data".to_owned()]));
}

#[test]
fn suffix_still_rejects_other_glob_syntax() {
    assert!(simple_suffix(&["*.txt".to_owned()]));
    assert!(!simple_suffix(&["{a,b}".to_owned()]));
}
