#[macro_use]
extern crate subject;

#[test]
fn rendered() {
    assert_eq!(format!("data").trim(), "from disk");
}
