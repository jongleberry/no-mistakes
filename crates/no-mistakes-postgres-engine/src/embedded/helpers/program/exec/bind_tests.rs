//! Fragments a caller lends, and parameters that destructure them.

use super::names;
use crate::embedded::helpers::program::tests::{exec, exec_as, fails, lit, load, object, one};
use crate::embedded::helpers::{FragmentArg, SiteArg};
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;

fn fragment(sql: &str) -> SiteArg {
    SiteArg::Fragment(FragmentArg(Box::new(RecoveredSql {
        origins: vec![0; sql.len()],
        sql: sql.to_string(),
        line: 1,
        positions: Vec::new(),
        invocations: Default::default(),
    })))
}

#[test]
fn a_destructured_parameter_binds_each_local_name() {
    let p = load("fragments.ts");
    assert_eq!(names(&p["appended"]), ["id", "tail"]);
    assert_eq!(names(&p["renamed"]), ["last"]);
    assert_eq!(names(&p["reads"]), ["tail"]);
}

#[test]
fn destructured_fragments_are_copied_into_the_result() {
    let p = load("fragments.ts");
    let tail = || fragment(" FOR SHARE");
    let given = object(&[("id", SiteArg::Scalar), ("tail", tail())]);
    assert_eq!(one(&p, "appended", &[given]), "sql:SELECT $1 FOR SHARE");
    let given = object(&[("tail", tail())]);
    assert_eq!(one(&p, "renamed", &[given]), "sql:SELECT 1 FOR SHARE");
    for args in [vec![], vec![SiteArg::Undefined], vec![object(&[])]] {
        assert_eq!(one(&p, "defaulted", &args), "sql:SELECT 1 LIMIT 1");
    }
}

#[test]
fn a_choice_runs_each_arm_and_fails_when_one_cannot() {
    let p = load("fragments.ts");
    let share = object(&[("id", SiteArg::Scalar), ("tail", fragment(" FOR SHARE"))]);
    let limit = object(&[("id", SiteArg::Scalar), ("tail", fragment(" LIMIT 1"))]);
    let outcomes = exec_as(
        &p,
        "appended",
        &[SiteArg::Choice(vec![share.clone(), limit].into())],
        true,
    );
    assert_eq!(
        outcomes,
        Some(vec![
            "sql:SELECT $1 FOR SHARE".to_string(),
            "sql:SELECT $1 LIMIT 1".to_string()
        ])
    );
    let unknown = object(&[("id", SiteArg::Scalar), ("tail", SiteArg::Scalar)]);
    let mixed = [SiteArg::Choice(vec![share, unknown].into())];
    assert_eq!(exec_as(&p, "appended", &mixed, true), None);
    fails(&p, "appended", &mixed);
}

#[test]
fn an_unknown_fragment_can_be_tested_but_not_copied() {
    let p = load("fragments.ts");
    let unknown = object(&[("id", SiteArg::Scalar), ("tail", SiteArg::Scalar)]);
    fails(&p, "appended", std::slice::from_ref(&unknown));
    fails(&p, "appended", &[SiteArg::Scalar]);
    assert_eq!(
        exec(&p, "whenGiven", &[unknown]).map(|all| all.len()),
        Some(2)
    );
}

#[test]
fn only_an_object_can_be_destructured() {
    let p = load("fragments.ts");
    for value in [
        SiteArg::Null,
        lit("x"),
        fragment("x"),
        SiteArg::Array(vec![].into()),
    ] {
        fails(&p, "defaulted", &[value]);
    }
    fails(&p, "whenGiven", &[]);
    fails(&p, "whenGiven", &[SiteArg::Builder]);
}

/// The caller still holds a lent builder, so a change to it would be missed.
#[test]
fn a_lent_fragment_is_never_changed_or_handed_back() {
    let p = load("fragments.ts");
    let given = object(&[("tail", fragment("x"))]);
    fails(&p, "appendsTo", std::slice::from_ref(&given));
    fails(&p, "returnsIt", &[given]);
    fails(&p, "extended", &[fragment("x")]);
}

#[test]
fn a_helper_lends_only_text_it_knows() {
    let p = load("fragments.ts");
    assert_eq!(one(&p, "lendsItsOwn", &[]), "sql:SELECT 1 LIMIT 1");
    assert_eq!(
        one(&p, "lendsInArray", &[]),
        "sql:SELECT 1 LIMIT 1 OFFSET 1"
    );
    let lent = [fragment(" FOR SHARE")];
    assert_eq!(one(&p, "forwards", &lent), "sql:SELECT 1 FOR SHARE");
    // What a caller's own builder held before the call is not visible.
    fails(&p, "forwards", &[SiteArg::Builder]);
}

/// A key written before an unknown spread may be replaced by it.
#[test]
fn a_fragment_beside_unknown_properties_is_known_when_written_last() {
    let p = load("fragments.ts");
    let options = [SiteArg::Scalar];
    assert_eq!(one(&p, "spreadFirst", &options), "sql:SELECT $1 LIMIT 1");
    fails(&p, "spreadLast", &options);
}

#[test]
fn a_scalar_result_is_not_read_as_undefined() {
    let p = load("fragments.ts");
    fails(&p, "scalar", &[object(&[("status", SiteArg::Scalar)])]);
}

/// `isOpen` takes a plain parameter, so only its caller knows that the run is
/// strict.
#[test]
fn a_helper_runs_as_strictly_as_its_caller() {
    let p = load("fragments.ts");
    let status = object(&[("status", SiteArg::Scalar)]);
    fails(&p, "forwardsScalar", &[status]);
    let unknown = [SiteArg::Scalar];
    assert_eq!(exec_as(&p, "assumesScalar", &unknown, true), None);
    let assumed = exec_as(&p, "assumesScalar", &unknown, false);
    assert_eq!(assumed, Some(vec!["sql:SELECT 1".to_string()]));
    // One helper assumes a scalar, and the other needs a strict run.
    fails(&p, "assumesAndLends", &unknown);
}
