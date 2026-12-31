pub const SQL: &str = include_str!("read.sql");
#[test]
fn reads_one() { assert_eq!(SQL.trim(), "SELECT 1"); }
