//! ```
//! assert!(true);
//! ```

pub fn value() -> &'static str {
    include_str!("../fixtures/value.txt")
}

#[test]
fn reads_value() {
    assert_eq!(value(), "one\n");
}
