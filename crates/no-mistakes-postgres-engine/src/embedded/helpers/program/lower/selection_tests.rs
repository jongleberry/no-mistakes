//! Nested switch, ternary, and if/else returns of complete SQL.

use super::super::super::tests::{exec, fails, lit, load, one};
use super::super::super::Expr;
use super::completes;
use crate::embedded::helpers::SiteArg;

#[test]
fn complete_sql_leaf_is_a_selection_and_a_bool_is_not() {
    assert!(completes(&Expr::Sql(Vec::new(), Vec::new(), false)));
    assert!(!completes(&Expr::Bool(true)));
}

#[test]
fn nested_selections_compose_until_the_variant_bound() {
    let p = load("selection.ts");
    let scalar = SiteArg::Scalar;
    assert_eq!(
        exec(&p, "switchTernary", &[scalar.clone(), scalar.clone()]).unwrap(),
        [
            "str:SELECT g_old",
            "str:SELECT g_new",
            "str:SELECT o_old",
            "str:SELECT o_new",
        ]
    );
    assert_eq!(
        one(&p, "switchTernary", &[lit("github"), SiteArg::Bool(true)]),
        "str:SELECT g_old"
    );
    assert_eq!(
        exec(&p, "switchIf", &[scalar.clone(), scalar.clone()]).unwrap(),
        [
            "str:SELECT if_g_old",
            "str:SELECT if_g_new",
            "str:SELECT if_o_old",
            "str:SELECT if_o_new",
        ]
    );
    assert_eq!(
        exec(
            &p,
            "elseIf",
            &[scalar.clone(), scalar.clone(), scalar.clone()]
        )
        .unwrap(),
        ["str:SELECT ei_a", "str:SELECT ei_b", "str:SELECT ei_c"]
    );
    assert_eq!(
        exec(&p, "defaultTernary", &[scalar.clone(), scalar.clone()]).unwrap(),
        [
            "str:SELECT kept",
            "str:SELECT def_old",
            "str:SELECT def_new"
        ]
    );
    assert_eq!(
        exec(&p, "defaultTernary", &[lit("missing"), scalar.clone()]).unwrap(),
        ["str:SELECT def_old", "str:SELECT def_new"]
    );
    assert_eq!(
        exec(&p, "ternarySwitch", &[scalar.clone(), scalar.clone()]).unwrap(),
        [
            "str:SELECT gh_a",
            "str:SELECT gh_b",
            "str:SELECT fr_a",
            "str:SELECT fr_b",
        ]
    );
    assert_eq!(
        exec(&p, "ifElseReturns", &[scalar.clone(), scalar.clone()]).unwrap(),
        [
            "str:SELECT ie_g_old",
            "str:SELECT ie_g_new",
            "str:SELECT ie_o_old",
            "str:SELECT ie_o_new",
        ]
    );
    assert_eq!(
        one(
            &p,
            "everyTest",
            &[
                lit("bool"),
                scalar.clone(),
                scalar.clone(),
                scalar.clone(),
                scalar.clone()
            ]
        ),
        "str:SELECT bool_a"
    );
    assert_eq!(
        one(
            &p,
            "everyTest",
            &[
                lit("sql"),
                SiteArg::Bool(false),
                scalar.clone(),
                scalar.clone(),
                scalar.clone()
            ]
        ),
        "sql:SELECT tagged_new"
    );
    assert_eq!(
        exec(&p, "overBound", &[lit("a"), scalar.clone(), scalar.clone()]).unwrap(),
        [
            "str:SELECT a1",
            "str:SELECT a2",
            "str:SELECT a3",
            "str:SELECT a4"
        ]
    );
    assert!(p.contains_key("overBound"));
    fails(&p, "overBound", &[scalar.clone(), scalar.clone(), scalar]);
    for name in ["nonLiteral", "added", "callTest", "partialIf", "localArm"] {
        assert!(!p.contains_key(name), "{name} must not lower to a program");
        fails(&p, name, &[SiteArg::Scalar]);
    }
}

#[test]
fn member_keys_stay_distinct_and_compound_tests_stop_at_the_bound() {
    let p = load("selection.ts");
    let scalar = SiteArg::Scalar;
    assert_eq!(
        exec(&p, "repeatedMember", std::slice::from_ref(&scalar)).unwrap(),
        ["str:SELECT once", "str:SELECT off"]
    );
    assert_eq!(
        exec(&p, "dottedMember", std::slice::from_ref(&scalar)).unwrap(),
        [
            "str:SELECT bracket",
            "str:SELECT dotted",
            "str:SELECT neither"
        ]
    );
    assert_eq!(
        exec(
            &p,
            "compoundUnder",
            &[
                scalar.clone(),
                scalar.clone(),
                scalar.clone(),
                scalar.clone(),
                scalar.clone(),
                scalar.clone()
            ]
        )
        .unwrap(),
        ["str:SELECT yes", "str:SELECT no"]
    );
    assert_eq!(
        one(
            &p,
            "compoundBound",
            &[
                SiteArg::Bool(true),
                SiteArg::Bool(false),
                SiteArg::Bool(true),
                SiteArg::Bool(false),
                SiteArg::Bool(true),
                SiteArg::Bool(false),
                SiteArg::Bool(true),
                SiteArg::Bool(false),
            ]
        ),
        "str:SELECT yes"
    );
    fails(
        &p,
        "compoundBound",
        &[
            scalar.clone(),
            scalar.clone(),
            scalar.clone(),
            scalar.clone(),
            scalar.clone(),
            scalar.clone(),
            scalar.clone(),
            scalar,
        ],
    );
}

#[test]
fn literal_lengths_select_only_reachable_sql() {
    let p = load("selection.ts");
    assert_eq!(one(&p, "emptyLength", &[]), "str:SELECT 1");
    assert_eq!(one(&p, "exactLength", &[lit("one")]), "str:SELECT 1");
    assert_eq!(exec(&p, "openLength", &[SiteArg::Scalar]).unwrap().len(), 2);
}
