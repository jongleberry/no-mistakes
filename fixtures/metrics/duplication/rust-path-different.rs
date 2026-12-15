pub fn parse_record(input: &str) -> Result<usize, std::fmt::Error> {
    let trimmed = input.trim();
    let count = trimmed.len();
    if count == 0 {
        return Err(std::fmt::Error::other("empty"));
    }
    Ok(count)
}
