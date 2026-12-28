use super::*;
use crate::embedded::helpers::program::exec::val::Obj;

#[test]
fn projects_plain_strict_hidden_array_and_spread_objects() {
    assert!(call_arg(&Val::Plain, true) == CallArg::NoBuilder);
    assert!(call_arg(&Val::Unknown, true) == CallArg::MayHoldBuilder);
    assert!(call_arg(&Val::Unknown, false) == CallArg::NoBuilder);
    assert!(call_arg(&Val::Hidden(vec![0]), false) == CallArg::MayHoldBuilder);
    assert!(call_arg(&Val::Free, false) == CallArg::MayHoldBuilder);
    assert!(call_arg(&Val::Arr(vec![Val::Plain, Val::Null].into()), true) == CallArg::NoBuilder);
    assert!(call_arg(&Val::Arr(vec![Val::Sql(0)].into()), true) == CallArg::MayHoldBuilder);
    assert!(call_args(&[Val::Sql(0), Val::Plain], true) == [CallArg::Builder, CallArg::NoBuilder]);

    let obj = Val::Obj(Obj {
        props: vec![
            ("before".into(), Val::Plain),
            ("dup".into(), Val::Sql(0)),
            (SPREAD.into(), Val::Hidden(vec![0])),
            ("dup".into(), Val::Plain),
            ("after".into(), Val::Plain),
        ]
        .into(),
        open: false,
    });
    let expected = CallArg::Object(
        vec![
            ("before".into(), CallArg::MayHoldBuilder),
            ("dup".into(), CallArg::NoBuilder),
            ("after".into(), CallArg::NoBuilder),
        ]
        .into(),
        true,
    );
    assert!(call_arg(&obj, true) == expected);

    let closed_plain = Val::Obj(Obj {
        props: vec![("a".into(), Val::Plain)].into(),
        open: false,
    });
    assert!(call_arg(&closed_plain, true) == CallArg::NoBuilder);
}
