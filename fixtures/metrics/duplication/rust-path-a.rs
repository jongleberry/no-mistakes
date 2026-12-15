#!/usr/bin/env rust-script
/// Doc comment that should be ignored by duplication tokenization.
pub fn parse_record(input: &str) -> Result<usize, std::io::Error> {
    let trimmed = input.trim();
    let count = trimmed.len();
    if count == 0 {
        return Err(std::io::Error::other("empty"));
    }
    Ok(count)
}
