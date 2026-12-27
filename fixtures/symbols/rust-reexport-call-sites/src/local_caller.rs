pub fn run(bytes: &[u8]) -> usize {
    crate::codec::local_decode(bytes)
}
