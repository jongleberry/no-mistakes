#[test]
#[should_panic]
fn payload() {
    panic!(subject::value());
}
