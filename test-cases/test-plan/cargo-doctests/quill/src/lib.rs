#[doc = include_str!("../README.md")]
pub fn count() -> usize { 2 }

#[test]
fn unit() { assert_eq!(count(), 2); }
