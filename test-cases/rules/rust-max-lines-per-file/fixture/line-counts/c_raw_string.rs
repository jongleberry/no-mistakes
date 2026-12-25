use std::ffi::CStr;

const PATTERN: &CStr = cr#"/*
a "single quote
*/"#;
// comment after raw c-string
const NOTE: &str = "first

last";
// trailing comment
pub fn len() -> usize {
    PATTERN.count_bytes() + NOTE.len()
}
