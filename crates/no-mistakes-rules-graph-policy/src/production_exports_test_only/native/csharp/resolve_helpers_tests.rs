use super::mention_active;
use std::collections::BTreeSet;

fn holds(conditions: &[(&str, bool)], defines: Option<&BTreeSet<String>>) -> bool {
    let conditions: Vec<_> = conditions
        .iter()
        .map(|(n, h)| ((*n).to_owned(), *h))
        .collect();
    mention_active(&conditions, defines)
}

#[test]
fn literal_conditions_decide_and_unknown_symbols_stay_active() {
    assert!(holds(&[], None));
    assert!(holds(&[("true", true)], None));
    assert!(!holds(&[("true", false)], None));
    assert!(!holds(&[("false", true)], None));
    assert!(holds(&[("false", false)], None));
    assert!(holds(&[("", false)], None));
    assert!(holds(&[("DEBUG", true)], None));
    assert!(holds(&[("DEBUG", false)], None));
}

#[test]
fn defined_symbols_rule_out_the_negated_branch() {
    let defines = BTreeSet::from(["DEBUG".to_owned()]);
    assert!(holds(&[("DEBUG", true)], Some(&defines)));
    assert!(!holds(&[("DEBUG", false)], Some(&defines)));
    assert!(holds(&[("RELEASE", false)], Some(&defines)));
}
