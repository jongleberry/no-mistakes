use super::*;
use crate::python::assigns::collect_assigned;
use crate::python::syntax::parse;
use ruff_python_ast::Stmt;
use std::collections::{BTreeMap, HashSet};

fn parse_stmts(src: &str) -> Vec<Stmt> {
    parse(src).expect("valid python").body.to_vec()
}

#[test]
fn collect_pattern_names_covers_all_variants() {
    let stmts = parse_stmts(
        r#"
match subject:
    case [a, *b]:
        pass
    case {"k": c, **rest}:
        pass
    case Point(d, x=e):
        pass
    case (f | g) as h:
        pass
    case 1 | None:
        pass
"#,
    );
    let Stmt::Match(m) = &stmts[0] else {
        panic!("expected match");
    };
    let mut names = HashSet::new();
    for case in &m.cases {
        collect_pattern_names(&case.pattern, &mut names);
    }
    let expected: HashSet<String> = ["a", "b", "c", "rest", "d", "e", "f", "g", "h"]
        .into_iter()
        .map(String::from)
        .collect();
    assert_eq!(names, expected);
    let mut wild_stmts = parse_stmts("match x:\n    case _:\n        pass");
    let Stmt::Match(wild_match) = wild_stmts.remove(0) else {
        panic!("expected match");
    };
    assert!(is_irrefutable_pattern(&wild_match.cases[0].pattern));
    assert!(!is_irrefutable_pattern(&m.cases[0].pattern));
}

#[test]
fn non_empty_iter_and_control_exits_cover_variants() {
    for src in ["[1]", "(1,)", "{1}", "{'k': 1}", "'ab'", "b'ab'"] {
        let Stmt::Expr(e) = &parse_stmts(src)[0] else {
            panic!("expected expr");
        };
        assert!(is_non_empty_iter(&e.value), "{src}");
    }
    for src in ["[]", "items"] {
        let Stmt::Expr(e) = &parse_stmts(src)[0] else {
            panic!("expected expr");
        };
        assert!(!is_non_empty_iter(&e.value), "{src}");
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Bind {
        A,
        B,
        Unc(u8),
    }
    impl ScopeBinding for Bind {
        fn to_uncertain(&self) -> Self {
            match self {
                Self::A => Self::Unc(1),
                Self::B => Self::Unc(2),
                Self::Unc(bits) => Self::Unc(*bits),
            }
        }
        fn combine_uncertain(self, other: Self) -> Self {
            let (Self::Unc(a), Self::Unc(b)) = (self.to_uncertain(), other.to_uncertain()) else {
                unreachable!()
            };
            Self::Unc(a | b)
        }
    }

    let mut try_slot: Option<BTreeMap<String, Bind>> = None;
    let s_a = BTreeMap::from([("x".to_owned(), Bind::A)]);
    let s_b = BTreeMap::from([("x".to_owned(), Bind::B)]);
    let s_empty: BTreeMap<String, Bind> = BTreeMap::new();
    record_if_active(&mut try_slot, &s_a);
    assert!(try_slot.is_none());
    try_slot = Some(s_a.clone());
    record_if_active(&mut try_slot, &s_a);
    assert_eq!(try_slot.as_ref(), Some(&s_a));
    record_if_active(&mut try_slot, &s_b);
    assert_eq!(
        try_slot.as_ref().and_then(|m| m.get("x")),
        Some(&Bind::Unc(3))
    );

    let mut exits = LoopExits::default();
    exits.record_continue(&s_a);
    exits.record_continue(&s_a);
    exits.record_continue(&s_empty);
    assert_eq!(
        exits.continued.as_ref().and_then(|m| m.get("x")),
        Some(&Bind::Unc(1))
    );

    let lit_else = loop_else_entry(&s_a, &s_empty, &exits, true);
    assert_eq!(lit_else.get("x"), Some(&Bind::Unc(1)));
    assert_eq!(
        finish_loop(lit_else.clone(), s_empty.clone(), exits, false),
        lit_else
    );

    let mut brk_exits = LoopExits::default();
    brk_exits.record_break(&s_b);
    brk_exits.record_continue(&s_a);
    let dyn_else = loop_else_entry(&s_empty, &s_empty, &brk_exits, false);
    assert_eq!(dyn_else.get("x"), Some(&Bind::Unc(1)));
    let after_else = finish_loop(s_empty.clone(), s_empty, brk_exits, true);
    assert_eq!(after_else.get("x"), Some(&Bind::Unc(3)));
}

#[test]
fn walrus_and_target_helpers_cover_containers_and_conditionals() {
    let mut names = HashSet::new();
    let stmts = parse_stmts(
        r#"
(a, [b, *c]) = (1, [2, 3])
x = (w1 := 1) if cond else (w2 := 2)
y = [w3 := i for i in items if (w4 := i)]
z = {w5 := i for i in items}
d = {(w6 := i): (w7 := i) for i in items}
g = (w8 := i for i in items)
f = lambda p=(w9 := 1): (w_ignored := p)
s = f"{(w10 := 1)}"
t = (w11 := 1) and (w12 := 2)
"#,
    );
    collect_assigned(&stmts, &mut names);
    for expected in [
        "a", "b", "c", "x", "w1", "w2", "y", "w3", "w4", "z", "w5", "d", "w6", "w7", "g", "w8",
        "f", "w9", "s", "w10", "t", "w11", "w12",
    ] {
        assert!(names.contains(expected), "missing {expected} in {names:?}");
    }
    assert!(!names.contains("w_ignored"));

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum TestBind {
        Known,
        Other,
        Uncertain(u8),
    }
    impl ScopeBinding for TestBind {
        fn to_uncertain(&self) -> Self {
            match self {
                Self::Known => Self::Uncertain(1),
                Self::Other => Self::Uncertain(2),
                Self::Uncertain(bits) => Self::Uncertain(*bits),
            }
        }
        fn combine_uncertain(self, other: Self) -> Self {
            let (Self::Uncertain(a), Self::Uncertain(b)) =
                (self.to_uncertain(), other.to_uncertain())
            else {
                unreachable!()
            };
            Self::Uncertain(a | b)
        }
    }
    let resolve = |e: &Expr, _s: &BTreeMap<String, TestBind>| match e {
        Expr::Name(n) if n.id.as_str() == "same" => Some(TestBind::Known),
        Expr::Name(n) if n.id.as_str() == "alt" => Some(TestBind::Other),
        _ => None,
    };

    let mut scope: BTreeMap<String, TestBind> = BTreeMap::from([
        ("w1".into(), TestBind::Known),
        ("w2".into(), TestBind::Known),
        ("w3".into(), TestBind::Known),
        ("w9".into(), TestBind::Known),
        ("w11".into(), TestBind::Known),
        ("w12".into(), TestBind::Known),
    ]);
    for stmt in &stmts {
        if let Stmt::Assign(a) = stmt {
            apply_walrus(&a.value, &mut scope, false, resolve);
        }
    }
    assert_eq!(scope.get("w1"), Some(&TestBind::Uncertain(1)));
    assert_eq!(scope.get("w2"), Some(&TestBind::Uncertain(1)));
    assert_eq!(scope.get("w3"), Some(&TestBind::Uncertain(1)));
    assert!(!scope.contains_key("w9"));
    assert!(!scope.contains_key("w11"));
    assert_eq!(scope.get("w12"), Some(&TestBind::Uncertain(1)));

    let mut name_scope: BTreeMap<String, TestBind> =
        BTreeMap::from([("p".into(), TestBind::Known), ("q".into(), TestBind::Known)]);
    for src in [
        "cond and (p := alt)",
        "cond and (q := same)",
        "cond and (r := alt)",
    ] {
        let Stmt::Expr(e) = &parse_stmts(src)[0] else {
            panic!("expected expr");
        };
        apply_walrus(&e.value, &mut name_scope, false, resolve);
    }
    assert_eq!(name_scope.get("p"), Some(&TestBind::Uncertain(3)));
    assert_eq!(name_scope.get("q"), Some(&TestBind::Known));
    assert_eq!(name_scope.get("r"), Some(&TestBind::Uncertain(2)));

    let merged_ab = merge_scopes(&[
        BTreeMap::from([("x".into(), TestBind::Known)]),
        BTreeMap::from([("x".into(), TestBind::Other)]),
    ]);
    let merged_ba = merge_scopes(&[
        BTreeMap::from([("x".into(), TestBind::Other)]),
        BTreeMap::from([("x".into(), TestBind::Known)]),
    ]);
    assert_eq!(merged_ab, merged_ba);
    assert_eq!(merged_ab.get("x"), Some(&TestBind::Uncertain(3)));
}

#[test]
fn collect_assigned_covers_all_stmt_variants() {
    let stmts = parse_stmts(
        r#"
import a, b.c as d
from mod import e, f as g
t_ann: int = (w_ann := 1)
t_aug += (w_aug := 1)
del t_del, arr[(w_del := 1)]
type MyAlias = int
if (w_if := 1):
    in_if = 1
elif (w_elif := 2):
    in_elif = 2
else:
    in_else = 3
for f_t in (w_for := xs):
    in_for = 1
else:
    in_for_else = 2
while (w_while := cond):
    in_while = 1
else:
    in_while_else = 2
with (w_with := ctx()) as with_t:
    in_with = 1
try:
    in_try = 1
except (w_exc := Err) as exc_t:
    in_except = 2
else:
    in_try_else = 3
finally:
    in_finally = 4
match (w_sub := val):
    case (m_cap) if (w_guard := True):
        in_match = 1
@(w_fdec := dec)
def fn(p=(w_fdef := 1)):
    return (w_ret := 1)
@(w_cdec := dec)
class Cls((w_cbase := Base), kw=(w_ckw := 1)):
    pass
(w_expr := 1)
raise (w_raise := Err()) from (w_cause := other)
assert (w_assert := cond), (w_msg := "boom")
global gx
nonlocal nx
pass
"#,
    );
    let mut out = HashSet::new();
    collect_assigned(&stmts, &mut out);
    for stmt in &stmts {
        if let Stmt::FunctionDef(f) = stmt {
            collect_assigned(&f.body, &mut out);
        }
    }
    for expected in [
        "a",
        "d",
        "e",
        "g",
        "t_ann",
        "w_ann",
        "t_aug",
        "w_aug",
        "t_del",
        "w_del",
        "MyAlias",
        "w_if",
        "in_if",
        "w_elif",
        "in_elif",
        "in_else",
        "f_t",
        "w_for",
        "in_for",
        "in_for_else",
        "w_while",
        "in_while",
        "in_while_else",
        "w_with",
        "with_t",
        "in_with",
        "in_try",
        "w_exc",
        "exc_t",
        "in_except",
        "in_try_else",
        "in_finally",
        "w_sub",
        "m_cap",
        "w_guard",
        "in_match",
        "w_fdec",
        "w_fdef",
        "fn",
        "w_cdec",
        "w_cbase",
        "w_ckw",
        "Cls",
        "w_expr",
        "w_raise",
        "w_cause",
        "w_assert",
        "w_msg",
        "w_ret",
    ] {
        assert!(out.contains(expected), "missing {expected} in {out:?}");
    }
}

#[test]
fn retry_bindings_merge_definite_and_uncertain() {
    use crate::python::bindings::Binding;
    use crate::python::uncertain::DynamoUncertain;

    let merge = |a: Option<Binding>, b: Option<Binding>| {
        let mut p1 = BTreeMap::new();
        let mut p2 = BTreeMap::new();
        if let Some(v) = a {
            p1.insert("k".to_owned(), v);
        }
        if let Some(v) = b {
            p2.insert("k".to_owned(), v);
        }
        merge_scopes(&[p1, p2]).remove("k")
    };

    assert_eq!(
        merge(
            Some(Binding::IntVar(Some(4))),
            Some(Binding::IntVar(Some(4)))
        ),
        Some(Binding::IntVar(Some(4)))
    );
    assert_eq!(
        merge(
            Some(Binding::IntVar(Some(0))),
            Some(Binding::IntVar(Some(1)))
        ),
        Some(Binding::IntVar(None))
    );
    assert_eq!(
        merge(Some(Binding::IntVar(Some(4))), None),
        Some(Binding::Uncertain(DynamoUncertain {
            int_var: true,
            ..Default::default()
        }))
    );
    assert_eq!(
        merge(Some(Binding::TimeModule), None),
        Some(Binding::Uncertain(DynamoUncertain {
            time_module: true,
            ..Default::default()
        }))
    );
    assert_eq!(
        merge(Some(Binding::BuiltinRange), None),
        Some(Binding::Uncertain(DynamoUncertain {
            builtin_range: true,
            ..Default::default()
        }))
    );

    let mut w_scope = BTreeMap::from([("n".to_owned(), Binding::IntVar(Some(0)))]);
    let Stmt::Expr(e) = &parse_stmts("cond and (n := 1)")[0] else {
        panic!("expected expr");
    };
    apply_walrus(
        &e.value,
        &mut w_scope,
        false,
        crate::python::bindings::resolve_expr,
    );
    assert_eq!(w_scope.get("n"), Some(&Binding::IntVar(None)));
}
