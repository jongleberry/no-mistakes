pub fn prefixes(bytes: &[u8], last: usize, end: usize) -> (&[u8], &[u8]) {
    (&bytes[..last + 1], &bytes[..=end - 1])
}
