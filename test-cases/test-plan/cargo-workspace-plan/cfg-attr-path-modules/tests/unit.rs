#[path = "../src/sys/unix.rs"]
mod imp;

#[test]
fn is_positive() {
    assert!(imp::code() > 0);
}
