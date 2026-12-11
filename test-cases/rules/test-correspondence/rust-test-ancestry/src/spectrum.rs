include!("declarations.rs");

#[test]
fn prism_curve() {
    assert_eq!(curvature::CURVE, 2);
}
