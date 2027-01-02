//! Joined lists: the text each call gives, and the forms that stay unread.
use super::super::super::tests::{exec, lit, load};
use super::MAX_ITEMS;
use crate::embedded::helpers::SiteArg;

#[test]
fn a_list_is_formatted_with_the_arguments_of_the_call() {
    let programs = load("columns.ts");
    let text = |name: &str, args: &[SiteArg]| exec(&programs, name, args);
    let one = |sql: &str| Some(vec![format!("str:{sql}")]);
    assert_eq!(text("aliased", &[lit("w")]), one("w.id, w.label"));
    assert_eq!(text("optionalAlias", &[]), one("id, label"));
    assert_eq!(text("optionalAlias", &[lit("w")]), one("w.id, w.label"));
    assert_eq!(text("nested", &[lit("w")]), one("w.id, w.label"));
    assert_eq!(text("branches", &[lit("w")]), one("id, label"));
    assert_eq!(text("branches", &[lit("x")]), one("id || label"));
    assert_eq!(text("branches", &[lit("")]), one("id"));
    assert_eq!(
        text("callbackForms", &[lit("w"), SiteArg::Scalar]),
        Some(vec!["str:id, label".into(), "str:id, w.label".into()])
    );
    // A constant of the module is a value, whatever it is.
    assert_eq!(
        text("constantTest", &[lit("w")]),
        Some(vec!["str:id, w.label".into(), "str:id, label".into()])
    );
}

#[test]
fn an_unknown_part_leaves_the_join_unread() {
    let programs = load("columns.ts");
    for name in [
        "aliased",
        "twoParameters",
        "destructured",
        "called",
        "multiline",
        "chained",
        "ordinary",
    ] {
        assert_eq!(exec(&programs, name, &[SiteArg::Scalar]), None, "{name}");
    }
    for name in [
        "twoParameters",
        "destructured",
        "called",
        "multiline",
        "chained",
    ] {
        assert_eq!(exec(&programs, name, &[lit("w")]), None, "{name}");
    }
}

#[test]
fn a_helper_that_only_joins_is_marked() {
    let programs = load("columns.ts");
    assert!(programs["ordinary"].join_only);
    assert!(programs["aliased"].join_only);
    assert!(!programs["callsOrdinary"].join_only);
    assert!(!programs["nested"].join_only);
}

#[test]
fn a_list_past_the_item_limit_stays_unread() {
    let programs = load("columns.ts");
    let join = |items| {
        exec(
            &programs,
            "ordinary",
            &[SiteArg::Array(vec![lit("a"); items].into())],
        )
    };
    let longest = format!("str:{}", vec!["a"; MAX_ITEMS].join(" "));
    assert_eq!(join(MAX_ITEMS), Some(vec![longest]));
    assert_eq!(join(MAX_ITEMS + 1), None);
}

#[test]
fn known_strings_reach_formatters_and_guards_without_certifying_dynamic_inputs() {
    let programs = load("format-items.ts");
    let one = |sql: &str| Some(vec![format!("str:{sql}")]);
    assert_eq!(
        exec(&programs, "columns", &[]),
        one("i.title, count(*) AS total")
    );
    assert_eq!(
        exec(&programs, "literalPrefix", &[]),
        one("p.title, count(*) AS total")
    );
    let names = SiteArg::Array(vec![lit("title")].into());
    assert_eq!(exec(&programs, "render", &[names, SiteArg::Scalar]), None);
    assert_eq!(exec(&programs, "guarded", &[lit("items")]), one("items"));
    for name in ["guarded", "validated"] {
        assert_eq!(exec(&programs, name, &[SiteArg::Scalar]), None);
    }
    for name in ["supplied", "optional"] {
        assert_eq!(
            exec(&programs, name, &[SiteArg::Scalar, lit("items")]),
            None
        );
    }
    assert_eq!(exec(&programs, "mutable", &[]), None);
    for name in ["forwarded", "otherTest", "computed"] {
        assert_eq!(exec(&programs, name, &[lit("abc")]), None, "{name}");
    }
    assert_eq!(exec(&programs, "leaked", &[]), None);
    assert_eq!(
        exec(&programs, "partial", &[SiteArg::Scalar, SiteArg::Scalar]),
        None
    );
    assert_eq!(
        exec(&programs, "multilineClause", &[lit("id")]),
        one("SELECT id FROM items ORDER BY\n  id LIMIT 3")
    );
    for unknown in [SiteArg::Scalar, lit("id\nFROM other"), lit("\u{10fffe}")] {
        assert_eq!(exec(&programs, "multilineClause", &[unknown]), None);
    }
    let shadowed = load("shadow-date.ts");
    assert_eq!(exec(&shadowed, "columns", &[]), None);
    assert_eq!(exec(&load("changed-keys.ts"), "columns", &[]), None);
    assert_eq!(
        exec(&shadowed, "check", &[lit("items"), SiteArg::Scalar]),
        None
    );
}

#[test]
fn runtime_guards_preserve_the_callers_sql() {
    let programs = load("runtime-guards.ts");
    assert!(!programs["changesBuilder"].keeps_builders());
    for name in ["byName", "byRow", "byInputs", "byBuilder"] {
        assert_eq!(
            exec(&programs, name, &[SiteArg::Scalar]),
            Some(vec![
                "sql:SELECT id FROM items WHERE name = $1 OFFSET 1".into()
            ]),
            "{name}"
        );
    }
}
