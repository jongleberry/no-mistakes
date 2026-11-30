pub fn lex_within_parser_cap(input: Option<i32>) -> Result<i32, &'static str> {
    let value = input.ok_or("missing")?;
    match value {
        0 => Ok(0),
        n if n > 10 => Ok(n),
        _ => Ok(1),
    }
}

pub fn lex_over_parser_cap(items: &[i32]) -> i32 {
    let mut total = 0;
    for item in items {
        match *item {
            0 => total += 1,
            1 => total += 2,
            2 if total > 0 => total += 3,
            n if n > 10 && total < 100 => total += n,
            _ => {}
        }
    }
    total
}
