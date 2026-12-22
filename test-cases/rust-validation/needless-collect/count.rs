pub fn active_count(flags: &[bool]) -> usize {
    flags.iter().copied().filter(|flag| *flag).count()
}
