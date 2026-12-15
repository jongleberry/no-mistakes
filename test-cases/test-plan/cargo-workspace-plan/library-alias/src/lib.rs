use std as rust_std;
pub fn value() -> &'static str { rust_std::include_str!("../data/template.json") }
