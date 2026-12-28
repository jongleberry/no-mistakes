use super::super::val::Obj;
use super::{CallArg, Container, Pairs, Val};

#[test]
fn shared_execution_values_and_call_shapes_compare_by_content() {
    let chain = |leaf: Val| {
        (0..25).fold(leaf, |child, _| {
            let array = Val::Arr(vec![child.clone(), child].into());
            Val::Obj(Obj {
                props: vec![("value".into(), array)].into(),
                open: false,
            })
        })
    };
    let mut seen = Pairs::default();
    assert!(chain(Val::Null).same(&chain(Val::Null), &mut seen));
    assert_eq!(seen.len(), 50);
    assert!(chain(Val::Bool(false)).ne(&chain(Val::Bool(true))));
    let shape = |leaf: CallArg| {
        (0..25).fold(leaf, |child, _| {
            CallArg::Object(
                vec![("x".into(), child.clone()), ("y".into(), child)].into(),
                false,
            )
        })
    };
    let first = shape(CallArg::Builder);
    assert!(first.node().is_some());
    assert!(first.eq(&shape(CallArg::Builder)));
    assert!(first.ne(&shape(CallArg::NoBuilder)));
}
