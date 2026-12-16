#[allow(unused_imports)]
#[macro_use(other)]
extern crate subject;

#[test]
fn rendered() {
    assert_eq!(format!("data").trim(), "data");
}
