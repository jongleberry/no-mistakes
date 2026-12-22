pub fn active_count(flags: &[bool]) -> usize {
    let active: Vec<bool> = flags.iter().copied().filter(|flag| *flag).collect();
    active.len()
}
