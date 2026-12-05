pub fn unknown_simple(x: u32) -> u32 {
    let mut total = 0;
    if x == 0 { total += 0; }
    if x == 1 { total += 1; }
    if x == 2 { total += 2; }
    if x == 3 { total += 3; }
    total
}
