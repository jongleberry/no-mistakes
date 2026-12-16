#[cfg_attr(test, macro_use(format))]
extern crate subject;

#[test]
fn rendered() {
    assert_eq!(format!("data").trim(), "from disk");
}
