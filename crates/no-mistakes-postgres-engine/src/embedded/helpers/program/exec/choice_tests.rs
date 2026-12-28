//! Bounded expansion of conditional helper arguments.

use super::{expand_args, present, width};
use crate::embedded::helpers::SiteArg;

fn object(open: bool, entries: &[(&str, SiteArg)]) -> SiteArg {
    let props = entries
        .iter()
        .map(|(key, value)| (key.to_string(), value.clone()))
        .collect();
    if open {
        SiteArg::OpenObject(props)
    } else {
        SiteArg::Object(props)
    }
}

#[test]
fn present_finds_a_choice_nested_in_containers() {
    let choice = SiteArg::Choice(vec![SiteArg::Bool(true), SiteArg::Bool(false)].into());
    assert!(!present(&[SiteArg::Scalar]));
    assert!(present(std::slice::from_ref(&choice)));
    assert!(present(&[SiteArg::Array(vec![choice.clone()].into())]));
    assert!(present(&[object(false, &[("value", choice.clone())])]));
    assert!(present(&[object(true, &[("value", choice)])]));
}

#[test]
fn expansion_flattens_and_deduplicates_nested_choices() {
    let yes = SiteArg::Bool(true);
    let no = SiteArg::Bool(false);
    let arg = SiteArg::Choice(
        vec![
            yes.clone(),
            yes.clone(),
            SiteArg::Choice(vec![no.clone(), yes.clone()].into()),
        ]
        .into(),
    );
    assert_eq!(width(&arg, &mut Default::default()), 4);
    assert_eq!(expand_args(&[arg]), Some(vec![vec![yes], vec![no]]));
}

#[test]
fn object_and_array_choices_expand_to_their_combinations() {
    let yes = SiteArg::Bool(true);
    let no = SiteArg::Bool(false);
    let one = SiteArg::Scalar;
    let two = SiteArg::Null;
    let arg = object(
        false,
        &[
            (
                "flag",
                SiteArg::Choice(vec![yes.clone(), no.clone()].into()),
            ),
            (
                "items",
                SiteArg::Array(vec![SiteArg::Choice(vec![one.clone(), two.clone()].into())].into()),
            ),
        ],
    );
    assert_eq!(width(&arg, &mut Default::default()), 4);
    let expanded = expand_args(&[arg]).unwrap();
    assert_eq!(expanded.len(), 4, "{expanded:?}");
    for flag in [yes, no] {
        for item in [one.clone(), two.clone()] {
            let expected = object(
                false,
                &[
                    ("flag", flag.clone()),
                    ("items", SiteArg::Array(vec![item].into())),
                ],
            );
            assert!(expanded.contains(&vec![expected]), "{expanded:?}");
        }
    }
}

#[test]
fn open_objects_expand_their_known_properties() {
    let yes = SiteArg::Bool(true);
    let no = SiteArg::Bool(false);
    let arg = object(
        true,
        &[(
            "flag",
            SiteArg::Choice(vec![yes.clone(), no.clone()].into()),
        )],
    );
    assert_eq!(
        expand_args(&[arg]),
        Some(vec![
            vec![object(true, &[("flag", yes)])],
            vec![object(true, &[("flag", no)])],
        ])
    );
}

#[test]
fn expansion_stops_before_multiplying_past_the_forms_limit() {
    let choice = SiteArg::Choice(vec![SiteArg::Bool(true), SiteArg::Bool(false)].into());
    let args = vec![choice; 5];
    assert_eq!(expand_args(&args), None);
}
