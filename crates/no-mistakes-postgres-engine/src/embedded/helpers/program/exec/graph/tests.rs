use super::super::val::Obj;
use super::{CallArg, Container, Pairs, Val};

#[test]
fn shared_execution_values_and_call_shapes_compare_by_content() {
    assert!(Val::TypeName == Val::TypeName);
    assert!(
        Val::Typed(crate::embedded::helpers::program::ScalarType::String)
            == Val::Typed(crate::embedded::helpers::program::ScalarType::String)
    );
    assert!(
        Val::Typed(crate::embedded::helpers::program::ScalarType::String)
            != Val::Typed(crate::embedded::helpers::program::ScalarType::Number)
    );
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

#[test]
fn property_order_matters_even_when_values_are_equal() {
    let left = [("x".into(), Val::Null), ("y".into(), Val::Null)];
    let right = [("y".into(), Val::Null), ("x".into(), Val::Null)];
    assert!(!super::properties(&left, &right, Val::eq));
}
