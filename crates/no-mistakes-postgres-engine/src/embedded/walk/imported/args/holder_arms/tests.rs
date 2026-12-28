use super::{merge, merge_arms, Container, Pairs, SiteArg};

fn chain(leaf: SiteArg) -> SiteArg {
    (0..25).fold(leaf, |child, _| {
        SiteArg::Object(vec![("x".into(), child.clone()), ("y".into(), child)].into())
    })
}

#[test]
fn shared_output_preserves_identity_and_compares_each_pair_once() {
    let left = chain(SiteArg::Null);
    let right = chain(SiteArg::Undefined);
    let mut merged = Pairs::default();
    let mut equal = Pairs::default();
    let result = merge(&left, &right, &mut merged, &mut equal);
    assert_eq!((merged.len(), equal.len()), (25, 25));
    let mut value = &result;
    for _ in 0..25 {
        let SiteArg::Object(props) = value else {
            panic!("lost shared record")
        };
        assert_eq!(props[0].1.node(), props[1].1.node());
        value = &props[0].1;
    }
    assert!(matches!(value, SiteArg::Hidden));
    let same = merge_arms(left.clone(), left.clone());
    assert_eq!(same.node(), left.node());
    let distinct = merge_arms(left.clone(), chain(SiteArg::Null));
    assert_eq!(distinct.node(), left.node());
}
