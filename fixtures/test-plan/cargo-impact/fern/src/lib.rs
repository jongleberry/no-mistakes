mod leaf;
pub fn count() -> usize { leaf::width() }

#[test]
fn self_check() { assert_eq!(count(), 7); }
