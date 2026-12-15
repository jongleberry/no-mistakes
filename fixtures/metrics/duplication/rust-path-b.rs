/// Completely different doc comment text that should still be ignored.
pub fn parse_value(raw: &str) -> Result<usize, std::io::Error> {
    let clean = raw.trim();
    let total = clean.len();
    if total == 0 {
        return Err(std::io::Error::other("empty"));
    }
    Ok(total)
}
