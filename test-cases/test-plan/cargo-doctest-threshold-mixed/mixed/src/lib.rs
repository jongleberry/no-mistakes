//! ```
//! assert_eq!(mixed::answer(), 42);
//! ```

pub fn answer() -> usize { 42 }

#[test]
fn unit() { assert_eq!(answer(), 42); }
