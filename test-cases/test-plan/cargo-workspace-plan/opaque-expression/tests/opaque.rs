macro_rules! evaluate {
    ($expr:expr) => { $expr };
}

#[test]
fn hidden() {
    assert_eq!(evaluate!(subject::value()), 1);
}
