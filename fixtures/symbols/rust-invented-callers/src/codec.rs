pub fn encode<B: AsRef<[u8]>>(input: B) -> usize {
    input.as_ref().len()
}

#[allow(non_snake_case)]
pub fn B(v: &[u8]) -> usize {
    v.len()
}

pub fn quote(v: &[u8]) -> usize {
    v.len() + 2
}
