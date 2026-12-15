pub fn value() -> u8 { 1 }

#[test]
fn local() { assert_eq!(value(), 1); }
