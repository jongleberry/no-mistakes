//! Values that a later spread may replace, and results that hold a builder.

use super::{builders_in, may_hold_sql, Val};
use crate::embedded::helpers::program::tests::{exec, exec_as, fails, load};
use crate::embedded::helpers::{FragmentArg, SiteArg};
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;

fn open_tail() -> SiteArg {
    let sql = " LIMIT 1".to_string();
    let tail = SiteArg::Fragment(FragmentArg(Box::new(RecoveredSql {
        origins: vec![0; sql.len()],
        sql,
        line: 1,
        positions: Vec::new(),
        invocations: Default::default(),
    })));
    SiteArg::OpenObject(vec![("tail".into(), tail)].into())
}

/// Neither an empty fragment nor a plain value: both would hide its lock.
#[test]
fn a_replaceable_fragment_is_never_part_of_the_text() {
    let p = load("replaced.ts");
    for name in [
        "toAppended",
        "toFiltered",
        "toAppendedWhole",
        "toFilteredWhole",
        "toAppendedOwn",
        "toFilteredOwn",
        "inPlace",
        "readsOwn",
    ] {
        fails(&p, name, &[SiteArg::Scalar]);
    }
}

#[test]
fn a_result_still_holds_the_builders_of_its_arguments() {
    let p = load("replaced.ts");
    let loose = |name: &str, args: &[SiteArg]| exec_as(&p, name, args, false);
    let one = |text: &str| Some(vec![text.to_string()]);
    assert_eq!(loose("same", &[open_tail()]), one("held[0]"));
    assert_eq!(loose("copied", &[open_tail()]), one("held[0]"));
    assert_eq!(loose("same", &[SiteArg::Hidden]), one("held[0]"));
    assert_eq!(loose("same", &[SiteArg::Scalar]), one("void"));
    assert_eq!(loose("listed", &[SiteArg::Builder]), one("held[0]+0:"));
    assert_eq!(loose("own", &[]), one("held[]"));
    assert_eq!(
        loose("labelled", &[SiteArg::Builder]),
        one("textobj:SELECT 1 held[0]+0:")
    );
    // A strict run skips no call, so it needs no such value.
    assert_eq!(exec_as(&p, "own", &[], true), None);
}

#[test]
fn a_property_may_come_from_every_spread_after_it() {
    let p = load("replaced.ts");
    fails(&p, "merged", &[SiteArg::Scalar, SiteArg::Scalar]);
    assert_eq!(
        exec(&p, "writtenLast", &[SiteArg::Scalar]),
        Some(vec!["sql:SELECT 1 LIMIT 1".to_string()])
    );
}

/// A name from outside the helper can be a fragment, so a value that holds one
/// is no plain value, although no builder of the helper is in it.
#[test]
fn a_value_from_outside_may_be_sql() {
    let builders = |value: &Val| {
        let mut found = Vec::new();
        builders_in(value, &mut found);
        found
    };
    let outside = Val::Arr(vec![Val::Unknown, Val::Free].into());
    assert!(may_hold_sql(&outside));
    assert_eq!(builders(&outside), Vec::<usize>::new());
    let hidden = Val::Arr(vec![Val::Hidden(vec![2])].into());
    assert!(may_hold_sql(&hidden));
    assert_eq!(builders(&hidden), vec![2]);
    assert!(!may_hold_sql(&Val::Arr(
        vec![Val::Unknown, Val::Null].into()
    )));
}
