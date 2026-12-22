use super::extract_held_client_branch::{
    clear_name, invalidate_key, merge_branch, merge_plain, resolve_arm, test_key, Arm,
    ConditionalAlias,
};
use super::extract_held_client_hold::Hold;
use crate::ast::parse;
use oxc_allocator::Allocator;
use oxc_span::SourceType;
use std::path::Path;

fn hold(names: &[&str], conditional: Vec<ConditionalAlias>) -> Hold {
    Hold {
        names: names.iter().map(|name| name.to_string()).collect(),
        hidden: Vec::new(),
        conditional,
        connect_call_start: 1,
        connect_call_end: 2,
        start: 3,
        end: 4,
        factory_end_methods: None,
        scoped_id: None,
    }
}

fn entry(name: &str, key: &str, arm: Arm) -> ConditionalAlias {
    ConditionalAlias {
        name: name.to_owned(),
        key: key.to_owned(),
        arm,
    }
}

fn entries(specs: &[(&str, &str, Arm)]) -> Vec<ConditionalAlias> {
    specs
        .iter()
        .map(|(name, key, arm)| entry(name, key, *arm))
        .collect()
}

#[test]
fn test_key_reads_bare_and_inverted_identifiers_only() {
    let allocator = Allocator::default();
    let key_of = |source: &str| {
        let parsed = parse(Path::new("sample.ts"), &allocator, source, SourceType::ts());
        let oxc_ast::ast::Statement::IfStatement(branch) = &parsed.program.body[0] else {
            panic!("expected an if statement");
        };
        test_key(&branch.test)
    };
    assert_eq!(key_of("if (x) {}"), Some(("x".to_owned(), true)));
    assert_eq!(key_of("if (!x) {}"), Some(("x".to_owned(), false)));
    assert_eq!(key_of("if (!!x) {}"), Some(("x".to_owned(), true)));
    assert_eq!(key_of("if (x === null) {}"), None);
    assert_eq!(key_of("if (-x) {}"), None);
}

#[test]
fn resolve_arm_promotes_the_matching_side_and_drops_the_other() {
    let mut holds = vec![hold(
        &["client"],
        vec![
            entry("b", "x", Arm::Positive),
            entry("a", "x", Arm::Negative),
            entry("outer", "y", Arm::Positive),
        ],
    )];
    resolve_arm(&mut holds, "x", true);
    assert_eq!(holds[0].names, ["client".to_owned(), "b".to_owned()]);
    assert_eq!(holds[0].conditional, [entry("outer", "y", Arm::Positive)]);
}

#[test]
fn resolve_arm_does_not_duplicate_a_name_already_held() {
    let mut holds = vec![hold(&["b"], vec![entry("b", "x", Arm::Positive)])];
    resolve_arm(&mut holds, "x", true);
    assert_eq!(holds[0].names, ["b".to_owned()]);
    assert!(holds[0].conditional.is_empty());
}

#[test]
fn merge_branch_preserves_single_arm_names_as_conditional() {
    let mut left = hold(&["client", "b"], Vec::new());
    let right = hold(&["client", "a"], Vec::new());
    merge_branch(&mut left, &right, "x", true);
    assert_eq!(
        left.conditional,
        entries(&[("b", "x", Arm::Positive), ("a", "x", Arm::Negative)])
    );
}

#[test]
fn merge_branch_inverted_test_flips_the_arms() {
    let mut left = hold(&["client", "b"], Vec::new());
    let right = hold(&["client", "a"], Vec::new());
    merge_branch(&mut left, &right, "x", false);
    assert_eq!(
        left.conditional,
        entries(&[("b", "x", Arm::Negative), ("a", "x", Arm::Positive)])
    );
}

#[test]
fn merge_plain_keeps_only_entries_both_arms_agree_on() {
    let mut left = hold(
        &["client"],
        vec![
            entry("b", "x", Arm::Positive),
            entry("c", "y", Arm::Negative),
        ],
    );
    let right = hold(&["client"], vec![entry("b", "x", Arm::Positive)]);
    merge_plain(&mut left, &right);
    assert_eq!(left.conditional, [entry("b", "x", Arm::Positive)]);
}

#[test]
fn merge_branch_preserves_shared_entries_with_other_keys() {
    let mut left = hold(
        &["client", "b"],
        vec![
            entry("d", "y", Arm::Positive),
            entry("e", "y", Arm::Negative),
        ],
    );
    let right = hold(
        &["client", "a"],
        vec![
            entry("d", "y", Arm::Positive),
            entry("f", "y", Arm::Positive),
        ],
    );
    merge_branch(&mut left, &right, "x", true);
    assert_eq!(
        left.conditional,
        entries(&[
            ("b", "x", Arm::Positive),
            ("a", "x", Arm::Negative),
            ("d", "y", Arm::Positive),
        ])
    );
}

#[test]
fn merge_branch_drops_entries_keyed_on_this_joins_condition() {
    let mut left = hold(&["client", "b"], vec![entry("g", "x", Arm::Positive)]);
    let right = hold(&["client", "a"], vec![entry("g", "x", Arm::Positive)]);
    merge_branch(&mut left, &right, "x", true);
    assert_eq!(
        left.conditional,
        entries(&[("b", "x", Arm::Positive), ("a", "x", Arm::Negative)])
    );
}

#[test]
fn invalidate_key_and_clear_name_drop_only_matching_entries() {
    let mut holds = vec![hold(
        &["client"],
        vec![
            entry("b", "x", Arm::Positive),
            entry("c", "y", Arm::Negative),
        ],
    )];
    invalidate_key(&mut holds, "x");
    assert_eq!(holds[0].conditional, [entry("c", "y", Arm::Negative)]);
    clear_name(&mut holds, "c");
    assert!(holds[0].conditional.is_empty());
}
