fn classify(flags: [bool; 8]) -> usize {
    let mut score = 0;
    if flags[0] { score += 1; }
    if flags[1] { score += 1; }
    if flags[2] { score += 1; }
    if flags[3] { score += 1; }
    if flags[4] { score += 1; }
    if flags[5] { score += 1; }
    if flags[6] { score += 1; }
    if flags[7] { score += 1; }
    score
}
